//! Invoke pipeline (chapter 24). Tests 1–4.

use std::time::Duration;

use orbiteus_auth::refresh_hash;
use orbiteus_core::{Actor, Principal, new_id};
use orbiteus_modules::{ActionDef, ModuleRegistry};
use orbiteus_rbac::{Op, PolicySet};
use orbiteus_store::{AuditEntry, Outcome};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration as TimeDelta, OffsetDateTime};
use uuid::Uuid;

use crate::builtin::{self, Ctx};
use crate::effects;
use crate::error::ActionError;
use crate::handlers::{HandlerRegistry, ModuleCall};
use crate::schema;
use crate::subst::subst;

/// Kernel + principal for one call.
pub struct InvokeContext<'a> {
    /// sqlx.
    pub pool: &'a PgPool,
    /// Modules.
    pub registry: &'a ModuleRegistry,
    /// Grants.
    pub policies: &'a PolicySet,
    /// Cached roles.
    pub roles: &'a [String],
    /// Caller.
    pub principal: &'a Principal,
    /// Default timeout.
    pub timeout: Duration,
    /// Compiled `module:` functions.
    pub handlers: &'a HandlerRegistry,
    /// Connector types.
    pub connectors: &'a orbiteus_connectors::ConnectorRegistry,
    /// Outbound HTTP.
    pub http: &'a reqwest::Client,
    /// Secrets key / timeouts.
    pub cfg: &'a orbiteus_core::Config,
    /// MCP client identity for audit (`mcp_client`); `None` on REST.
    pub mcp_client: Option<Value>,
    /// Redis for post-commit realtime (cloned `ConnectionManager`).
    pub redis: redis::aio::ConnectionManager,
    /// Decrypted BYOK payload when the action sets `needs_llm` (never logged).
    pub llm: Option<Value>,
}

/// Success body.
pub struct InvokeOk {
    /// Run id.
    pub run_id: Uuid,
    /// `succeeded` or `queued`.
    pub status: &'static str,
    /// Handler output.
    pub output: Value,
}

struct HandlerOut {
    output: Value,
    status: &'static str,
}

async fn load_tenant_llm(ctx: &InvokeContext<'_>) -> Option<Value> {
    let row = sqlx::query(
        r#"
        SELECT provider, base_url, api_key_enc, default_model
        FROM kernel_ai_credentials
        WHERE tenant_id = $1 AND is_active
        ORDER BY is_default DESC, created_at ASC
        LIMIT 1
        "#,
    )
    .bind(ctx.principal.tenant_id)
    .fetch_optional(ctx.pool)
    .await
    .ok()??;
    use sqlx::Row;
    let provider: String = row.try_get("provider").ok()?;
    let base_url: Option<String> = row.try_get("base_url").ok().flatten();
    let enc: Option<Vec<u8>> = row.try_get("api_key_enc").ok().flatten();
    let api_key = enc.and_then(|b| {
        orbiteus_auth::crypto::decrypt(ctx.cfg, &b)
            .ok()
            .and_then(|p| String::from_utf8(p).ok())
    });
    let model: String = row.try_get("default_model").unwrap_or_default();
    Some(json!({
        "provider": provider,
        "base_url": base_url,
        "api_key": api_key,
        "model": model,
    }))
}

fn actor_str(actor: Actor) -> &'static str {
    match actor {
        Actor::User => "user",
        Actor::Ai => "ai",
        Actor::System => "system",
        Actor::Portal => "portal",
    }
}

/// All `requires` granted.
pub fn can_invoke(
    policies: &PolicySet,
    principal: &Principal,
    roles: &[String],
    action: &ActionDef,
) -> bool {
    action.requires.iter().all(|req| {
        req.rsplit_once(':').is_some_and(|(object, op)| {
            Op::parse(op).is_some_and(|op| policies.can(principal, roles, object, op))
        })
    })
}

fn summary(title: &str, input: &Value) -> String {
    let mut s = title.to_string();
    if let Some(obj) = input.as_object() {
        for (k, v) in obj {
            s.push(' ');
            s.push_str(k);
            s.push('=');
            match v {
                Value::String(x) => s.push_str(x),
                other => s.push_str(&other.to_string()),
            }
        }
    }
    if s.len() > 300 {
        s.truncate(300);
    }
    s
}

async fn audit_invoke(
    ctx: &InvokeContext<'_>,
    action_id: &str,
    outcome: Outcome,
    input: &Value,
) -> Result<(), ActionError> {
    orbiteus_store::record_standalone(
        ctx.pool,
        AuditEntry {
            principal: ctx.principal,
            object: None,
            record_id: None,
            operation: "action.invoke",
            action_id: Some(action_id),
            outcome,
            diff: Some(json!({"input": input})),
            metadata: mcp_meta(ctx),
        },
    )
    .await
    .map_err(|e| ActionError::Internal(e.to_string()))
}

fn mcp_meta(ctx: &InvokeContext<'_>) -> Value {
    let mut m = serde_json::Map::new();
    if let Some(c) = &ctx.mcp_client {
        m.insert("mcp_client".into(), c.clone());
        if let Some(id) = c.get("run_id") {
            m.insert("agent_run_id".into(), id.clone());
        }
    }
    Value::Object(m)
}

/// `GET /actions` items.
pub fn list_invocable(
    registry: &ModuleRegistry,
    policies: &PolicySet,
    principal: &Principal,
    roles: &[String],
) -> Vec<Value> {
    let mut items = Vec::new();
    for m in registry.modules.values() {
        for a in &m.actions.action {
            if can_invoke(policies, principal, roles, a) {
                items.push(json!({
                    "id": a.id,
                    "title": a.title,
                    "description": a.description,
                    "confirm": a.confirm,
                    "input_schema": a.input_schema,
                }));
            }
        }
    }
    items
}

/// POST invoke.
pub async fn invoke(
    ctx: &InvokeContext<'_>,
    action_id: &str,
    input: Value,
    confirm_token: Option<&str>,
) -> Result<InvokeOk, ActionError> {
    let Some(action) = ctx.registry.action(action_id) else {
        return Err(ActionError::NotFound);
    };
    if !can_invoke(ctx.policies, ctx.principal, ctx.roles, action) {
        let _ = audit_invoke(ctx, action_id, Outcome::Denied, &input).await;
        return Err(ActionError::Forbidden);
    }
    if let Err(e) = schema::validate(&action.input_schema, &input) {
        let _ = audit_invoke(ctx, action_id, Outcome::Error, &input).await;
        return Err(e);
    }

    let mut run_id = new_id();
    if action.confirm {
        match confirm_token {
            None | Some("") => {
                let token = format!("cfm_{}", new_id().as_simple());
                let expires = OffsetDateTime::now_utc() + TimeDelta::minutes(10);
                let mut tx = ctx
                    .pool
                    .begin()
                    .await
                    .map_err(|e| ActionError::Internal(e.to_string()))?;
                orbiteus_store::action_runs::insert(
                    &mut tx,
                    run_id,
                    ctx.principal.tenant_id,
                    action_id,
                    ctx.principal.user_id,
                    actor_str(ctx.principal.actor),
                    "awaiting_confirmation",
                    &input,
                    Some(&refresh_hash(&token)),
                    Some(expires),
                    &ctx.principal.request_id,
                )
                .await
                .map_err(|e| ActionError::Internal(e.to_string()))?;
                orbiteus_store::record(
                    &mut tx,
                    AuditEntry {
                        principal: ctx.principal,
                        object: None,
                        record_id: None,
                        operation: "action.confirm_requested",
                        action_id: Some(action_id),
                        outcome: Outcome::Ok,
                        diff: None,
                        metadata: json!({"input": input}),
                    },
                )
                .await
                .map_err(|e| ActionError::Internal(e.to_string()))?;
                tx.commit()
                    .await
                    .map_err(|e| ActionError::Internal(e.to_string()))?;
                return Err(ActionError::ConfirmationRequired {
                    run_id,
                    confirm_token: token,
                    summary: summary(&action.title, &input),
                });
            }
            Some(token) => {
                let row = orbiteus_store::action_runs::get_by_confirm_hash(
                    ctx.pool,
                    ctx.principal.tenant_id,
                    ctx.principal.user_id,
                    &refresh_hash(token),
                )
                .await
                .map_err(|e| ActionError::Internal(e.to_string()))?;
                let Some(row) = row else {
                    let _ = audit_invoke(ctx, action_id, Outcome::Error, &input).await;
                    return Err(ActionError::ConfirmationMismatch);
                };
                if row.action_id != action_id
                    || row.status != "awaiting_confirmation"
                    || row.input != input
                {
                    let _ = audit_invoke(ctx, action_id, Outcome::Error, &input).await;
                    return Err(ActionError::ConfirmationMismatch);
                }
                if row
                    .confirm_expires_at
                    .is_some_and(|e| e < OffsetDateTime::now_utc())
                {
                    let _ = audit_invoke(ctx, action_id, Outcome::Error, &input).await;
                    return Err(ActionError::ConfirmationMismatch);
                }
                run_id = row.id;
            }
        }
    }

    let timeout = action
        .timeout_ms
        .map(Duration::from_millis)
        .unwrap_or(ctx.timeout);
    let mut params = subst(
        &Value::Object(action.params.clone().into_iter().collect()),
        &input,
    );
    if let Some(obj) = params.as_object_mut() {
        for key in ["q", "filter", "sort", "limit", "fields", "count"] {
            if let Some(v) = input.get(key) {
                obj.entry(key.to_string()).or_insert(v.clone());
            }
        }
    }
    let object = action.object.clone();
    let handler = action.handler.clone();
    let output_schema = action.output_schema.clone();
    let action_id_owned = action.id.clone();

    persist_running(ctx, run_id, &action_id_owned, &input, !action.confirm).await?;
    let llm = if action.needs_llm {
        match &ctx.llm {
            Some(v) => Some(v.clone()),
            None => load_tenant_llm(ctx).await,
        }
    } else {
        None
    };
    let work = execute_handler(
        ctx,
        run_id,
        &action_id_owned,
        &handler,
        object.as_deref(),
        &params,
        &input,
        output_schema.as_ref(),
        llm.as_ref(),
    );
    match tokio::time::timeout(timeout, work).await {
        Ok(Ok(out)) => Ok(InvokeOk {
            run_id,
            status: out.status,
            output: out.output,
        }),
        Ok(Err(e)) => {
            let _ = orbiteus_store::action_runs::fail_if_running(
                ctx.pool,
                run_id,
                &json!({"message": e.to_string()}),
            )
            .await;
            if !matches!(e, ActionError::ConfirmationRequired { .. }) {
                let _ = audit_invoke(ctx, action_id, Outcome::Error, &input).await;
            }
            Err(e)
        }
        Err(_) => {
            let _ = orbiteus_store::action_runs::fail_if_running(
                ctx.pool,
                run_id,
                &json!({"code": "action.timeout"}),
            )
            .await;
            let _ = audit_invoke(ctx, action_id, Outcome::Error, &input).await;
            Err(ActionError::Timeout)
        }
    }
}

async fn persist_running(
    ctx: &InvokeContext<'_>,
    run_id: Uuid,
    action_id: &str,
    input: &Value,
    insert_run: bool,
) -> Result<(), ActionError> {
    let mut tx = ctx
        .pool
        .begin()
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
    if insert_run {
        orbiteus_store::action_runs::insert(
            &mut tx,
            run_id,
            ctx.principal.tenant_id,
            action_id,
            ctx.principal.user_id,
            actor_str(ctx.principal.actor),
            "running",
            input,
            None,
            None,
            &ctx.principal.request_id,
        )
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
    } else {
        orbiteus_store::action_runs::set_running(&mut tx, run_id)
            .await
            .map_err(|e| ActionError::Internal(e.to_string()))?;
    }
    tx.commit()
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn execute_handler(
    ctx: &InvokeContext<'_>,
    run_id: Uuid,
    action_id: &str,
    handler: &str,
    object: Option<&str>,
    params: &Value,
    input: &Value,
    output_schema: Option<&Value>,
    llm: Option<&Value>,
) -> Result<HandlerOut, ActionError> {
    let mut tx = ctx
        .pool
        .begin()
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
    let bctx = Ctx {
        pool: ctx.pool,
        policies: ctx.policies,
        roles: ctx.roles,
        principal: ctx.principal,
    };
    let output = match handler {
        "builtin:search" => {
            let object = object.ok_or_else(|| ActionError::Internal("object required".into()))?;
            builtin::search(&bctx, ctx.registry, object, params).await?
        }
        "builtin:get" => {
            let object = object.ok_or_else(|| ActionError::Internal("object required".into()))?;
            builtin::get(&bctx, ctx.registry, object, input).await?
        }
        "builtin:create" => {
            let object = object.ok_or_else(|| ActionError::Internal("object required".into()))?;
            builtin::create(
                &mut tx,
                &bctx,
                ctx.registry,
                object,
                action_id,
                params,
                input,
            )
            .await?
        }
        "builtin:update" => {
            let object = object.ok_or_else(|| ActionError::Internal("object required".into()))?;
            builtin::update(&mut tx, &bctx, ctx.registry, object, action_id, input).await?
        }
        "builtin:connector_call" => {
            crate::connector::run(&mut tx, ctx, params, input, run_id).await?
        }
        "builtin:mail_send" => crate::mail::send(&mut tx, &bctx, params, input, run_id).await?,
        h if h.starts_with("module:") => {
            let path = h.trim_start_matches("module:");
            let Some(fun) = ctx.handlers.get(path) else {
                return Err(ActionError::Unsupported("module:"));
            };
            let result = fun
                .invoke(
                    &mut tx,
                    ModuleCall {
                        pool: ctx.pool,
                        modules: ctx.registry,
                        policies: ctx.policies,
                        roles: ctx.roles,
                        principal: ctx.principal,
                        params,
                        input,
                        run_id,
                        action_id,
                        llm,
                    },
                )
                .await?;
            let queued = effects::apply(
                &mut tx,
                &bctx,
                ctx.registry,
                action_id,
                run_id,
                &result.effects,
            )
            .await?;
            let output = result.output;
            if let Some(schema) = output_schema {
                schema::validate(schema, &output)?;
            }
            let status = if queued { "queued" } else { "succeeded" };
            finish_ok(tx, ctx, run_id, action_id, input, status, &output).await?;
            return Ok(HandlerOut { output, status });
        }
        other => {
            return Err(ActionError::Internal(format!("unknown handler `{other}`")));
        }
    };
    if let Some(schema) = output_schema {
        schema::validate(schema, &output)?;
    }
    let status = if handler == "builtin:mail_send" || handler == "builtin:connector_call" {
        if output.get("queued").and_then(Value::as_bool) == Some(true) {
            "queued"
        } else {
            "succeeded"
        }
    } else {
        "succeeded"
    };
    finish_ok(tx, ctx, run_id, action_id, input, status, &output).await?;
    Ok(HandlerOut { output, status })
}

async fn finish_ok(
    mut tx: orbiteus_store::PgTransaction<'_>,
    ctx: &InvokeContext<'_>,
    run_id: Uuid,
    action_id: &str,
    input: &Value,
    status: &'static str,
    output: &Value,
) -> Result<(), ActionError> {
    orbiteus_store::action_runs::finish(&mut tx, run_id, status, Some(output), None)
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
    orbiteus_store::record(
        &mut tx,
        AuditEntry {
            principal: ctx.principal,
            object: None,
            record_id: None,
            operation: "action.invoke",
            action_id: Some(action_id),
            outcome: Outcome::Ok,
            diff: Some(json!({"input": input})),
            metadata: mcp_meta(ctx),
        },
    )
    .await
    .map_err(|e| ActionError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
    let mut redis = ctx.redis.clone();
    let env = orbiteus_core::realtime::action_run_envelope(ctx.principal.tenant_id, run_id, status);
    let ch = orbiteus_core::realtime::channel(ctx.principal.tenant_id);
    let body = orbiteus_core::realtime::encode(&env);
    if let Err(e) = redis::cmd("PUBLISH")
        .arg(&ch)
        .arg(&body)
        .query_async::<isize>(&mut redis)
        .await
    {
        tracing::warn!(error = %e, "realtime publish failed");
    }
    Ok(())
}
