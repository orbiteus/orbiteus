//! `/api/v2/actions` and `/api/v2/action-runs`.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use orbiteus_actions::{ActionError, InvokeContext, invoke, list_invocable};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::idempotency::{Stored, with_idempotency};
use crate::state::AppState;

fn map_err(e: ActionError) -> ApiError {
    match e {
        ActionError::NotFound => ApiError::ActionNotFound,
        ActionError::Forbidden => ApiError::Forbidden,
        ActionError::Validation(errors) => ApiError::Validation(errors),
        ActionError::ConfirmationRequired {
            run_id,
            confirm_token,
            summary,
        } => ApiError::ConfirmationRequired {
            run_id,
            confirm_token,
            summary,
        },
        ActionError::ConfirmationMismatch => ApiError::ConfirmationMismatch,
        ActionError::Precondition { etag } => ApiError::Precondition { etag },
        ActionError::Timeout => ApiError::ActionTimeout,
        ActionError::Unique => ApiError::Unique("unique.violation".into()),
        ActionError::ObjectNotFound => ApiError::NotFound,
        ActionError::Unsupported(h) => ApiError::Internal(format!("handler `{h}` is not enabled")),
        ActionError::Internal(s) => ApiError::Internal(s),
        ActionError::Domain { code, message } => ApiError::Domain {
            code,
            detail: message,
        },
    }
}

#[derive(Deserialize)]
pub struct InvokeBody {
    #[serde(default)]
    input: Value,
    #[serde(default)]
    confirm_token: Option<String>,
}

/// GET invocable actions.
#[utoipa::path(get, path = "/api/v2/actions", operation_id = "get_api_v2_actions", tag = "actions", summary = "Invocable actions", responses((status = 200, description = "ok")))]
pub async fn list_actions(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Value>, ApiError> {
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items = list_invocable(&state.registry, &state.policies, &user.principal, &roles);
    Ok(Json(json!({ "items": items })))
}

/// POST invoke.
#[utoipa::path(post, path = "/api/v2/actions/{action_id}", operation_id = "post_api_v2_actions_action_id", tag = "actions", summary = "Invoke action", responses((status = 200, description = "ok")))]
pub async fn invoke_action(
    State(state): State<AppState>,
    user: AuthUser,
    Path(action_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .map(str::to_string);
    let path = format!("/api/v2/actions/{action_id}");
    with_idempotency(
        &state,
        &user,
        "POST",
        &path,
        key.as_deref(),
        &body,
        || async { invoke_inner(&state, &user, &action_id, &body).await },
    )
    .await
}

async fn invoke_inner(
    state: &AppState,
    user: &AuthUser,
    action_id: &str,
    body: &[u8],
) -> Result<Stored, ApiError> {
    let parsed: InvokeBody = if body.is_empty() {
        InvokeBody {
            input: json!({}),
            confirm_token: None,
        }
    } else {
        serde_json::from_slice(body).map_err(|e| ApiError::BadBody(e.to_string()))?
    };
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let ctx = InvokeContext {
        pool: &state.sqlx,
        registry: &state.registry,
        policies: &state.policies,
        roles: &roles,
        principal: &user.principal,
        timeout: std::time::Duration::from_millis(state.cfg.action_timeout_ms),
        handlers: &state.handlers,
        connectors: &state.connectors,
        http: &state.http,
        cfg: &state.cfg,
        mcp_client: None,
        redis: state.redis.clone(),
        llm: None,
    };
    let input = if parsed.input.is_null() {
        json!({})
    } else {
        parsed.input
    };
    let ok = invoke(&ctx, action_id, input, parsed.confirm_token.as_deref())
        .await
        .map_err(map_err)?;
    Ok(Stored {
        status: 200,
        body: json!({
            "run_id": ok.run_id,
            "status": ok.status,
            "output": ok.output,
        }),
        etag: None,
    })
}

#[derive(Deserialize, Default)]
pub struct RunQuery {
    #[serde(default)]
    all: bool,
    action_id: Option<String>,
    status: Option<String>,
    #[serde(default = "default_limit")]
    limit: i64,
    #[serde(default)]
    offset: i64,
}

fn default_limit() -> i64 {
    50
}

fn run_json(r: &orbiteus_store::action_runs::ActionRun) -> Value {
    json!({
        "id": r.id,
        "action_id": r.action_id,
        "user_id": r.user_id,
        "actor": r.actor,
        "status": r.status,
        "input": r.input,
        "output": r.output,
        "error": r.error,
        "request_id": r.request_id,
        "created_at": r.created_at.to_string(),
        "finished_at": r.finished_at.map(|t| t.to_string()),
    })
}

/// GET `/action-runs`.
#[utoipa::path(get, path = "/api/v2/action-runs", operation_id = "get_api_v2_action_runs", tag = "actions", summary = "Action runs", responses((status = 200, description = "ok")))]
pub async fn list_runs(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<RunQuery>,
) -> Result<Json<Value>, ApiError> {
    if !(1..=100).contains(&q.limit) || q.offset < 0 {
        return Err(ApiError::Query("limit 1..=100, offset >= 0".into()));
    }
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let admin = state.policies.is_kernel_admin(&user.principal, &roles);
    if q.all && !admin {
        return Err(ApiError::Forbidden);
    }
    let user_filter = if q.all {
        None
    } else {
        Some(user.principal.user_id)
    };
    let rows = orbiteus_store::action_runs::list(
        &state.sqlx,
        user.principal.tenant_id,
        user_filter,
        q.action_id.as_deref(),
        q.status.as_deref(),
        q.limit,
        q.offset,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(json!({
        "items": rows.iter().map(run_json).collect::<Vec<_>>(),
        "limit": q.limit,
        "offset": q.offset,
    })))
}

/// GET `/action-runs/{id}`.
#[utoipa::path(get, path = "/api/v2/action-runs/{id}", operation_id = "get_api_v2_action_runs_id", tag = "actions", summary = "Action run", responses((status = 200, description = "ok")))]
pub async fn get_run(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let admin = state.policies.is_kernel_admin(&user.principal, &roles);
    let Some(row) = orbiteus_store::action_runs::get(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
    else {
        return Err(ApiError::NotFound);
    };
    if !admin && row.user_id != user.principal.user_id {
        return Err(ApiError::NotFound);
    }
    Ok(Json(run_json(&row)))
}

/// Owner rejects an awaiting confirmation; seeds eval `must_not_call`.
#[utoipa::path(post, path = "/api/v2/action-runs/{id}/reject", operation_id = "post_api_v2_action_runs_id_reject", tag = "actions", summary = "Reject confirmation", responses((status = 200, description = "ok")))]
pub async fn reject_run(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let Some(row) = orbiteus_store::action_runs::get(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
    else {
        return Err(ApiError::NotFound);
    };
    if row.user_id != user.principal.user_id {
        return Err(ApiError::NotFound);
    }
    if row.status != "awaiting_confirmation" {
        return Err(ApiError::Validation(vec![orbiteus_core::FieldError {
            pointer: "/status".into(),
            message: "not awaiting confirmation".into(),
        }]));
    }
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    orbiteus_store::action_runs::finish(
        &mut tx,
        id,
        "failed",
        None,
        Some(&json!({"code": "rejected"})),
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let prompt = format!("Rejected confirm for {}", row.action_id);
    let case_id = crate::evals::seed_must_not_from_reject(
        &state.sqlx,
        user.principal.tenant_id,
        &row.action_id,
        &prompt,
    )
    .await
    .map_err(ApiError::Internal)?;
    Ok(Json(json!({
        "id": id,
        "status": "failed",
        "eval_case_id": case_id
    })))
}
