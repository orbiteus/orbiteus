//! OpenAI-compatible embeddings client.

use orbiteus_core::Config;
use secrecy::ExposeSecret;
use serde_json::{Value, json};

use crate::error::KnowledgeError;

const DIM: usize = 1024;
const BATCH: usize = 64;

/// True when `ORB_EMBEDDINGS_URL` is set.
pub fn configured(cfg: &Config) -> bool {
    cfg.embeddings_url.is_some()
}

/// Embed texts in batches of 64. Empty provider ⇒ `None`.
pub async fn embed_texts(
    http: &reqwest::Client,
    cfg: &Config,
    texts: &[String],
) -> Result<Option<Vec<Vec<f32>>>, KnowledgeError> {
    let Some(base) = cfg.embeddings_url.as_deref() else {
        return Ok(None);
    };
    let model = cfg
        .embeddings_model
        .as_deref()
        .ok_or_else(|| KnowledgeError::Internal("embeddings model".into()))?;
    let mut all = Vec::with_capacity(texts.len());
    for chunk in texts.chunks(BATCH) {
        all.extend(embed_batch(http, cfg, base, model, chunk).await?);
    }
    Ok(Some(all))
}

async fn embed_batch(
    http: &reqwest::Client,
    cfg: &Config,
    base: &str,
    model: &str,
    input: &[String],
) -> Result<Vec<Vec<f32>>, KnowledgeError> {
    let url = format!("{}/embeddings", base.trim_end_matches('/'));
    let mut body = json!({ "model": model, "input": input });
    if cfg.embeddings_send_dimensions {
        body["dimensions"] = json!(DIM);
    }
    let mut req = http
        .post(url)
        .json(&body)
        .timeout(std::time::Duration::from_secs(60));
    if let Some(key) = &cfg.embeddings_api_key {
        req = req.bearer_auth(key.expose_secret());
    }
    let res = req
        .send()
        .await
        .map_err(|e| KnowledgeError::EmbeddingUnavailable(e.to_string()))?;
    let status = res.status();
    if status.as_u16() == 429 || status.is_server_error() {
        return Err(KnowledgeError::EmbeddingUnavailable(format!(
            "http {status}"
        )));
    }
    if !status.is_success() {
        return Err(KnowledgeError::EmbeddingUnavailable(format!(
            "http {status}"
        )));
    }
    let v: Value = res
        .json()
        .await
        .map_err(|e| KnowledgeError::EmbeddingUnavailable(e.to_string()))?;
    let data = v
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| KnowledgeError::EmbeddingUnavailable("no data".into()))?;
    let mut out = Vec::new();
    for item in data {
        let emb = item
            .get("embedding")
            .and_then(Value::as_array)
            .ok_or(KnowledgeError::EmbeddingDimension)?;
        if emb.len() != DIM {
            return Err(KnowledgeError::EmbeddingDimension);
        }
        let mut row = Vec::with_capacity(DIM);
        for n in emb {
            row.push(n.as_f64().unwrap_or(0.0) as f32);
        }
        out.push(row);
    }
    if out.len() != input.len() {
        return Err(KnowledgeError::EmbeddingUnavailable("batch size".into()));
    }
    Ok(out)
}
