//! Agents + mock LLM loop (F9/F10). Real providers are optional.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use orbiteus_core::new_id;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::admin::AdminUser;
use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

/// Ensure the built-in `assistant` agent exists.
pub async fn ensure_assistant(pool: &sqlx::PgPool, tenant_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO kernel_agents (id, tenant_id, code, name, instructions, is_system)
        VALUES ($1, $2, 'assistant', 'Assistant', 'You are the Orbiteus assistant. Use tools to answer from tenant data.', true)
        ON CONFLICT (tenant_id, code) DO NOTHING
        "#,
    )
    .bind(new_id())
    .bind(tenant_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// GET agents.
pub async fn list(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Value>, ApiError> {
    let _ = ensure_assistant(&state.sqlx, user.principal.tenant_id).await;
    let rows = sqlx::query(
        "SELECT id, code, name, active, is_system FROM kernel_agents WHERE tenant_id = $1 AND active ORDER BY code",
    )
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "code": r.get::<String, _>("code"),
                "name": r.get::<String, _>("name"),
                "is_system": r.get::<bool, _>("is_system"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
pub struct StartRun {
    prompt: String,
    conversation_id: Option<Uuid>,
}

/// Start a run (mock LLM in CI / no credential).
pub async fn start_run(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
    Json(body): Json<StartRun>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let _ = ensure_assistant(&state.sqlx, user.principal.tenant_id).await;
    let row = sqlx::query(
        "SELECT id, instructions FROM kernel_agents WHERE tenant_id = $1 AND code = $2 AND active",
    )
    .bind(user.principal.tenant_id)
    .bind(&code)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let agent_id: Uuid = row.try_get("id").map_err(|e| ApiError::Internal(e.to_string()))?;
    let rid = new_id();
    let conv = body.conversation_id.unwrap_or_else(new_id);
    sqlx::query(
        r#"
        INSERT INTO kernel_agent_runs
          (id, tenant_id, agent_id, user_id, conversation_id, trigger, status, prompt, messages)
        VALUES ($1,$2,$3,$4,$5,'chat','queued',$6,$7::jsonb)
        "#,
    )
    .bind(rid)
    .bind(user.principal.tenant_id)
    .bind(agent_id)
    .bind(user.principal.user_id)
    .bind(conv)
    .bind(&body.prompt)
    .bind(json!([{ "role": "user", "content": body.prompt }]))
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    orbiteus_store::enqueue(
        &mut tx,
        user.principal.tenant_id,
        "agent.run",
        json!({ "run_id": rid }),
        None,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut redis = state.redis.clone();
    crate::realtime::publish(
        &mut redis,
        &orbiteus_core::realtime::agent_run_envelope(user.principal.tenant_id, rid, "queued"),
    )
    .await;
    match execute_run(&state.sqlx, &mut redis, user.principal.tenant_id, rid).await {
        Ok(output) => Ok((
            StatusCode::CREATED,
            Json(json!({
                "id": rid,
                "status": "succeeded",
                "conversation_id": conv,
                "output": output,
                "mock": true
            })),
        )),
        Err(e) => Ok((
            StatusCode::CREATED,
            Json(json!({
                "id": rid,
                "status": "queued",
                "conversation_id": conv,
                "error": e,
                "mock": true
            })),
        )),
    }
}

/// Mock LLM loop used by HTTP and the worker.
pub async fn execute_run(
    pool: &sqlx::PgPool,
    redis: &mut redis::aio::ConnectionManager,
    tenant_id: Uuid,
    run_id: Uuid,
) -> Result<String, String> {
    let row = sqlx::query(
        "SELECT prompt, status FROM kernel_agent_runs WHERE id = $1 AND tenant_id = $2",
    )
    .bind(run_id)
    .bind(tenant_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "run missing".to_string())?;
    let status: String = row.try_get("status").unwrap_or_default();
    if status == "succeeded" || status == "cancelled" {
        let out: Option<String> = sqlx::query_scalar(
            "SELECT output FROM kernel_agent_runs WHERE id = $1 AND tenant_id = $2",
        )
        .bind(run_id)
        .bind(tenant_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?
        .flatten();
        return Ok(out.unwrap_or_default());
    }
    let prompt: String = row.try_get("prompt").unwrap_or_default();
    sqlx::query(
        "UPDATE kernel_agent_runs SET status = 'running' WHERE id = $1 AND tenant_id = $2 AND status IN ('queued','pending')",
    )
    .bind(run_id)
    .bind(tenant_id)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    crate::realtime::publish(
        redis,
        &orbiteus_core::realtime::agent_run_envelope(tenant_id, run_id, "running"),
    )
    .await;
    let output = mock_reply(&prompt);
    sqlx::query(
        r#"
        UPDATE kernel_agent_runs
        SET status = 'succeeded', output = $3, messages = messages || $4::jsonb, finished_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(run_id)
    .bind(tenant_id)
    .bind(&output)
    .bind(json!([{ "role": "assistant", "content": output }]))
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    crate::realtime::publish(
        redis,
        &orbiteus_core::realtime::agent_run_envelope(tenant_id, run_id, "succeeded"),
    )
    .await;
    Ok(output)
}

fn mock_reply(prompt: &str) -> String {
    format!("(mock) I received: {prompt}")
}

#[derive(Deserialize)]
pub struct RunFilter {
    conversation_id: Option<Uuid>,
    all: Option<bool>,
}

/// List runs.
pub async fn list_runs(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<RunFilter>,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        r#"
        SELECT id, agent_id, status, prompt, output, created_at
        FROM kernel_agent_runs
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR conversation_id = $2)
          AND ($3 OR user_id = $4)
        ORDER BY created_at DESC
        LIMIT 50
        "#,
    )
    .bind(user.principal.tenant_id)
    .bind(q.conversation_id)
    .bind(q.all.unwrap_or(false) && user.principal.is_superadmin)
    .bind(user.principal.user_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "status": r.get::<String, _>("status"),
                "prompt": r.get::<String, _>("prompt"),
                "output": r.get::<Option<String>, _>("output"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Get one run.
pub async fn get_run(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row = sqlx::query(
        "SELECT id, status, prompt, output, messages FROM kernel_agent_runs WHERE id = $1 AND tenant_id = $2 AND (user_id = $3 OR $4)",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .bind(user.principal.is_superadmin)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(json!({
        "id": row.get::<Uuid, _>("id"),
        "status": row.get::<String, _>("status"),
        "prompt": row.get::<String, _>("prompt"),
        "output": row.get::<Option<String>, _>("output"),
        "messages": row.get::<Value, _>("messages"),
    })))
}

/// Cancel.
pub async fn cancel(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    sqlx::query(
        "UPDATE kernel_agent_runs SET status = 'cancelled', finished_at = now() WHERE id = $1 AND tenant_id = $2 AND user_id = $3 AND status IN ('queued','running')",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(json!({ "id": id, "status": "cancelled" })))
}

#[derive(Deserialize)]
pub struct CredBody {
    provider: String,
    label: String,
    default_model: String,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
}

/// Admin credentials (keys never returned).
pub async fn list_credentials(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, provider, label, default_model, is_default, is_active, (api_key_enc IS NOT NULL) AS key_set FROM kernel_ai_credentials WHERE tenant_id = $1",
    )
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "provider": r.get::<String, _>("provider"),
                "label": r.get::<String, _>("label"),
                "default_model": r.get::<String, _>("default_model"),
                "is_default": r.get::<bool, _>("is_default"),
                "key_set": r.get::<bool, _>("key_set"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Create credential.
pub async fn create_credential(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<CredBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let enc = match body.api_key.as_deref() {
        Some(k) if !k.is_empty() => Some(
            orbiteus_auth::crypto::encrypt(&state.cfg, k.as_bytes())
                .map_err(|e| ApiError::Internal(e.to_string()))?,
        ),
        _ => None,
    };
    let id = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_ai_credentials (id, tenant_id, provider, label, base_url, api_key_enc, default_model)
        VALUES ($1,$2,$3,$4,$5,$6,$7)
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(&body.provider)
    .bind(&body.label)
    .bind(&body.base_url)
    .bind(enc.as_deref())
    .bind(&body.default_model)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "key_set": enc.is_some() }))))
}

/// Mock test connection.
pub async fn test_credential(
    State(_state): State<AppState>,
    AdminUser(_): AdminUser,
    Path(_id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "ok": true, "mock": true, "latency_ms": 1 })))
}
