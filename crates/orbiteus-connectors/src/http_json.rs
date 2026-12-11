//! Generic REST/JSON connector.

use std::collections::HashMap;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::ctx::{Connector, ConnectorCtx, PullPage};
use crate::error::ConnectorError;
use crate::ssrf::{SsrfMode, assert_url, reject_absolute_path};

/// Built-in `http_json`.
pub struct HttpJson;

#[derive(Debug, Deserialize)]
struct Cfg {
    base_url: String,
    #[serde(default)]
    timeout_ms: Option<u64>,
    #[serde(default)]
    resources: HashMap<String, Resource>,
    #[serde(default)]
    operations: HashMap<String, Operation>,
}

#[derive(Debug, Deserialize, Clone)]
struct Resource {
    path: String,
    #[serde(default)]
    cursor_param: Option<String>,
    #[serde(default = "default_items")]
    items_field: String,
    #[serde(default)]
    next_field: Option<String>,
    #[serde(default)]
    page_size_param: Option<String>,
    #[serde(default)]
    page_size: Option<u64>,
}

fn default_items() -> String {
    "data".into()
}

#[derive(Debug, Deserialize, Clone)]
struct Operation {
    method: String,
    path: String,
}

#[derive(Debug, Deserialize)]
struct Secrets {
    #[serde(default)]
    auth: Option<Auth>,
}

#[derive(Debug, Deserialize)]
struct Auth {
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    value: Option<String>,
}

fn parse_cfg(ctx: &ConnectorCtx) -> Result<Cfg, ConnectorError> {
    serde_json::from_value(ctx.config.clone())
        .map_err(|e| ConnectorError::InvalidInput(format!("config: {e}")))
}

fn parse_secrets(ctx: &ConnectorCtx) -> Result<Secrets, ConnectorError> {
    if ctx.secrets.is_null() {
        return Ok(Secrets { auth: None });
    }
    serde_json::from_value(ctx.secrets.clone())
        .map_err(|e| ConnectorError::InvalidInput(format!("secrets: {e}")))
}

fn no_crlf(label: &str, s: &str) -> Result<(), ConnectorError> {
    if s.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err(ConnectorError::InvalidInput(format!(
            "{label} must not contain CR/LF"
        )));
    }
    Ok(())
}

fn apply_auth(
    mut req: reqwest::RequestBuilder,
    secrets: &Secrets,
) -> Result<reqwest::RequestBuilder, ConnectorError> {
    let Some(auth) = &secrets.auth else {
        return Ok(req);
    };
    match auth.ty.as_str() {
        "bearer" => {
            let token = auth
                .token
                .as_deref()
                .ok_or_else(|| ConnectorError::InvalidInput("auth.token required".into()))?;
            no_crlf("auth.token", token)?;
            req = req.bearer_auth(token);
        }
        "basic" => {
            let u = auth
                .username
                .as_deref()
                .ok_or_else(|| ConnectorError::InvalidInput("auth.username required".into()))?;
            no_crlf("auth.username", u)?;
            if let Some(p) = auth.password.as_deref() {
                no_crlf("auth.password", p)?;
            }
            req = req.basic_auth(u, auth.password.as_deref());
        }
        "header" => {
            let name = auth
                .name
                .as_deref()
                .ok_or_else(|| ConnectorError::InvalidInput("auth.name required".into()))?;
            let value = auth
                .value
                .as_deref()
                .ok_or_else(|| ConnectorError::InvalidInput("auth.value required".into()))?;
            no_crlf("auth.name", name)?;
            no_crlf("auth.value", value)?;
            req = req.header(name, value);
        }
        other => {
            return Err(ConnectorError::InvalidInput(format!("auth.type `{other}`")));
        }
    }
    Ok(req)
}

fn join_url(base: &str, path: &str) -> Result<String, ConnectorError> {
    reject_absolute_path(path)?;
    let base = base.trim_end_matches('/');
    let url = if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/{path}")
    };
    assert_url(&url, SsrfMode::from_env())?;
    Ok(url)
}

fn fill_path(
    path: &str,
    input: &mut serde_json::Map<String, Value>,
) -> Result<String, ConnectorError> {
    let mut out = path.to_string();
    while let Some(start) = out.find('{') {
        let Some(end) = out[start..].find('}') else {
            return Err(ConnectorError::InvalidInput("unclosed { in path".into()));
        };
        let key = &out[start + 1..start + end];
        let Some(val) = input.remove(key) else {
            return Err(ConnectorError::InvalidInput(format!(
                "missing path param `{key}`"
            )));
        };
        let s = match val {
            Value::String(s) => s,
            other => other.to_string(),
        };
        out.replace_range(start..start + end + 1, &s);
    }
    Ok(out)
}

fn page_size(res: &Resource) -> u64 {
    res.page_size.unwrap_or(1000).clamp(1, 5000)
}

fn map_status(status: reqwest::StatusCode, retry: Option<u64>, body: &str) -> ConnectorError {
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return ConnectorError::Unauthorized;
    }
    if status.as_u16() == 404 {
        return ConnectorError::NotFound;
    }
    if status.as_u16() == 429 {
        return ConnectorError::RateLimited {
            retry_after_secs: retry,
        };
    }
    ConnectorError::Source(format!("{status}: {body}"))
}

fn retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok())
}

async fn send(
    _ctx: &ConnectorCtx,
    timeout: Duration,
    req: reqwest::RequestBuilder,
) -> Result<reqwest::Response, ConnectorError> {
    match tokio::time::timeout(timeout, req.send()).await {
        Ok(Ok(res)) => Ok(res),
        Ok(Err(e)) if e.is_timeout() => Err(ConnectorError::Timeout),
        Ok(Err(e)) => Err(ConnectorError::Source(e.to_string())),
        Err(_) => Err(ConnectorError::Timeout),
    }
}

#[async_trait::async_trait]
impl Connector for HttpJson {
    fn connector_type(&self) -> &'static str {
        "http_json"
    }

    fn config_schema(&self) -> Value {
        json!({
            "type": "object",
            "required": ["base_url"],
            "properties": {
                "base_url": { "type": "string" },
                "timeout_ms": { "type": "integer" },
                "resources": { "type": "object" },
                "operations": { "type": "object" }
            }
        })
    }

    fn secrets_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "auth": { "type": "object" }
            }
        })
    }

    async fn health(&self, ctx: &ConnectorCtx) -> Result<(), ConnectorError> {
        let cfg = parse_cfg(ctx)?;
        let secrets = parse_secrets(ctx)?;
        let timeout = Duration::from_millis(cfg.timeout_ms.unwrap_or(10_000));
        let path = cfg
            .resources
            .values()
            .next()
            .map(|r| r.path.as_str())
            .unwrap_or("/");
        let url = join_url(&cfg.base_url, path)?;
        let req = apply_auth(ctx.http.get(&url), &secrets)?;
        let res = send(ctx, timeout, req).await?;
        if res.status().is_success() {
            Ok(())
        } else {
            let st = res.status();
            let retry = retry_after(res.headers());
            let body = res.text().await.unwrap_or_default();
            Err(map_status(st, retry, &body))
        }
    }

    async fn pull(
        &self,
        ctx: &ConnectorCtx,
        remote: &str,
        cursor: Option<String>,
    ) -> Result<PullPage, ConnectorError> {
        let cfg = parse_cfg(ctx)?;
        let secrets = parse_secrets(ctx)?;
        let timeout = Duration::from_millis(cfg.timeout_ms.unwrap_or(120_000));
        let res = cfg
            .resources
            .get(remote)
            .ok_or_else(|| ConnectorError::InvalidInput(format!("unknown resource `{remote}`")))?;
        let url = join_url(&cfg.base_url, &res.path)?;
        loop {
            let mut req = apply_auth(ctx.http.get(&url), &secrets)?;
            if let Some(p) = &res.page_size_param {
                req = req.query(&[(p.as_str(), page_size(res))]);
            }
            if let (Some(p), Some(c)) = (res.cursor_param.as_deref(), cursor.as_deref()) {
                req = req.query(&[(p, c)]);
            }
            let response = send(ctx, timeout, req).await?;
            let st = response.status();
            let retry = retry_after(response.headers());
            if st.as_u16() == 429 {
                let wait = retry.unwrap_or(1);
                tokio::time::sleep(Duration::from_secs(wait.max(1))).await;
                continue;
            }
            let body = response.text().await.unwrap_or_default();
            if !st.is_success() {
                return Err(map_status(st, retry, &body));
            }
            let v: Value = serde_json::from_str(&body)
                .map_err(|e| ConnectorError::Source(format!("json: {e}")))?;
            let items = if res.items_field.is_empty() {
                v.as_array().cloned().unwrap_or_default()
            } else {
                v.get(&res.items_field)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
            };
            let mut records = Vec::new();
            for item in items {
                let Value::Object(map) = item else { continue };
                records.push(map);
            }
            let next = res
                .next_field
                .as_deref()
                .and_then(|f| v.get(f))
                .and_then(|x| match x {
                    Value::String(s) if !s.is_empty() => Some(s.clone()),
                    Value::Null => None,
                    other if !other.is_null() => Some(other.to_string()),
                    _ => None,
                });
            return Ok(PullPage {
                records,
                next_cursor: next,
            });
        }
    }

    async fn call(
        &self,
        ctx: &ConnectorCtx,
        operation: &str,
        input: Value,
    ) -> Result<Value, ConnectorError> {
        let cfg = parse_cfg(ctx)?;
        let secrets = parse_secrets(ctx)?;
        let timeout = Duration::from_millis(cfg.timeout_ms.unwrap_or(10_000));
        let op = cfg.operations.get(operation).ok_or_else(|| {
            ConnectorError::InvalidInput(format!("unknown operation `{operation}`"))
        })?;
        let mut map = match input {
            Value::Object(m) => m,
            Value::Null => serde_json::Map::new(),
            other => {
                return Err(ConnectorError::InvalidInput(format!(
                    "input must be object, got {other}"
                )));
            }
        };
        let path = fill_path(&op.path, &mut map)?;
        let url = join_url(&cfg.base_url, &path)?;
        let method = op.method.to_uppercase();
        let req = match method.as_str() {
            "GET" => {
                let req = ctx.http.get(&url);
                let pairs: Vec<(String, String)> = map
                    .into_iter()
                    .filter_map(|(k, v)| match v {
                        Value::Null => None,
                        Value::String(s) => Some((k, s)),
                        other => Some((k, other.to_string())),
                    })
                    .collect();
                req.query(&pairs)
            }
            "POST" => ctx.http.post(&url).json(&Value::Object(map)),
            "PUT" => ctx.http.put(&url).json(&Value::Object(map)),
            "PATCH" => ctx.http.patch(&url).json(&Value::Object(map)),
            "DELETE" => ctx.http.delete(&url),
            other => {
                return Err(ConnectorError::InvalidInput(format!("method `{other}`")));
            }
        };
        let req = apply_auth(req, &secrets)?;
        let response = send(ctx, timeout, req).await?;
        let st = response.status();
        let retry = retry_after(response.headers());
        let body = response.text().await.unwrap_or_default();
        if !st.is_success() {
            return Err(map_status(st, retry, &body));
        }
        if body.is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_str(&body).or_else(|_| Ok(json!({ "raw": body })))
    }
}
