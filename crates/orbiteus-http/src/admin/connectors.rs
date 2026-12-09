//! `/api/v2/admin/connectors*`.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use orbiteus_core::{FieldError, new_id};
use orbiteus_store::audit::{AuditEntry, Outcome, record_standalone};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize)]
pub struct ConnectorOut {
    id: Uuid,
    connector_type: String,
    name: String,
    config: Value,
    secrets_set: bool,
    enabled: bool,
    sync_interval_secs: Option<i32>,
    last_sync_at: Option<String>,
    last_error: Option<String>,
    created_at: String,
}

fn out(row: orbiteus_store::connectors::ConnectorInstance) -> ConnectorOut {
    ConnectorOut {
        id: row.id,
        connector_type: row.connector_type,
        name: row.name,
        config: row.config,
        secrets_set: row.secret_enc.as_ref().is_some_and(|b| !b.is_empty()),
        enabled: row.enabled,
        sync_interval_secs: row.sync_interval_secs,
        last_sync_at: row.last_sync_at.and_then(|t| t.format(&Rfc3339).ok()),
        last_error: row.last_error,
        created_at: row.created_at.format(&Rfc3339).unwrap_or_default(),
    }
}

#[derive(Deserialize)]
pub struct CreateBody {
    connector_type: String,
    name: String,
    #[serde(default)]
    config: Value,
    #[serde(default)]
    secrets: Option<Value>,
    #[serde(default)]
    sync_interval_secs: Option<i32>,
    #[serde(default = "default_true")]
    enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
pub struct PatchBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    config: Option<Value>,
    #[serde(default)]
    secrets: Option<Value>,
    #[serde(default)]
    sync_interval_secs: Option<Option<i32>>,
    #[serde(default)]
    enabled: Option<bool>,
}

fn map_store(e: orbiteus_store::StoreError) -> ApiError {
    match e {
        orbiteus_store::StoreError::Unique => ApiError::Unique("unique.violation".into()),
        other => ApiError::Internal(other.to_string()),
    }
}

/// `GET /api/v2/admin/connectors`.
#[utoipa::path(get, path = "/api/v2/admin/connectors", operation_id = "get_api_v2_admin_connectors", tag = "admin", summary = "List connectors", responses((status = 200, description = "ok")))]
pub async fn list_connectors(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let rows = orbiteus_store::connectors::list(&state.sqlx, user.principal.tenant_id)
        .await
        .map_err(map_store)?;
    let items: Vec<ConnectorOut> = rows.into_iter().map(out).collect();
    Ok(Json(json!({ "items": items })))
}

/// `POST /api/v2/admin/connectors`.
#[utoipa::path(post, path = "/api/v2/admin/connectors", operation_id = "post_api_v2_admin_connectors", tag = "admin", summary = "Create connector", responses((status = 200, description = "ok")))]
pub async fn create_connector(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<CreateBody>,
) -> Result<(StatusCode, Json<ConnectorOut>), ApiError> {
    if state.connectors.get(&body.connector_type).is_none() {
        return Err(ApiError::Validation(vec![FieldError {
            pointer: "/connector_type".into(),
            message: "unknown connector type".into(),
        }]));
    }
    if body.name.trim().is_empty() {
        return Err(ApiError::Validation(vec![FieldError {
            pointer: "/name".into(),
            message: "required".into(),
        }]));
    }
    let secret_enc = match body.secrets {
        Some(v) if !v.is_null() => {
            let bytes = serde_json::to_vec(&v).map_err(|e| ApiError::Internal(e.to_string()))?;
            Some(
                orbiteus_auth::crypto::encrypt(&state.cfg, &bytes)
                    .map_err(|e| ApiError::Internal(e.to_string()))?,
            )
        }
        _ => None,
    };
    let id = new_id();
    let row = orbiteus_store::connectors::ConnectorInstance {
        id,
        tenant_id: user.principal.tenant_id,
        connector_type: body.connector_type.clone(),
        name: body.name.clone(),
        config: if body.config.is_null() {
            json!({})
        } else {
            body.config
        },
        secret_enc,
        enabled: body.enabled,
        sync_interval_secs: body.sync_interval_secs,
        last_sync_at: None,
        last_error: None,
        created_at: time::OffsetDateTime::now_utc(),
    };
    orbiteus_store::connectors::insert(&state.sqlx, &row)
        .await
        .map_err(map_store)?;
    let _ = record_standalone(
        &state.sqlx,
        AuditEntry {
            principal: &user.principal,
            object: None,
            record_id: Some(id),
            operation: "admin.connector.create",
            action_id: None,
            outcome: Outcome::Ok,
            diff: Some(json!({"name": body.name, "connector_type": body.connector_type})),
            metadata: json!({}),
        },
    )
    .await;
    let stored = orbiteus_store::connectors::get(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(map_store)?
        .ok_or(ApiError::NotFound)?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.connector",
            Some(id),
            "create",
        )
        .await;
    Ok((StatusCode::CREATED, Json(out(stored))))
}

/// `GET /api/v2/admin/connectors/{id}`.
#[utoipa::path(get, path = "/api/v2/admin/connectors/{id}", operation_id = "get_api_v2_admin_connectors_id", tag = "admin", summary = "Get connector", responses((status = 200, description = "ok")))]
pub async fn get_connector(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ConnectorOut>, ApiError> {
    let row = orbiteus_store::connectors::get(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(map_store)?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(out(row)))
}

/// `PATCH /api/v2/admin/connectors/{id}`.
#[utoipa::path(patch, path = "/api/v2/admin/connectors/{id}", operation_id = "patch_api_v2_admin_connectors_id", tag = "admin", summary = "Patch connector", responses((status = 200, description = "ok")))]
pub async fn patch_connector(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
    Json(body): Json<PatchBody>,
) -> Result<Json<ConnectorOut>, ApiError> {
    let secret_enc = match body.secrets {
        Some(v) if !v.is_null() => {
            let bytes = serde_json::to_vec(&v).map_err(|e| ApiError::Internal(e.to_string()))?;
            Some(Some(
                orbiteus_auth::crypto::encrypt(&state.cfg, &bytes)
                    .map_err(|e| ApiError::Internal(e.to_string()))?,
            ))
        }
        Some(_) => Some(None),
        None => None,
    };
    let secret_ref = secret_enc
        .as_ref()
        .map(|o| o.as_ref().map(|v| v.as_slice()));
    let ok = orbiteus_store::connectors::update(
        &state.sqlx,
        user.principal.tenant_id,
        id,
        body.name.as_deref(),
        body.config.as_ref(),
        secret_ref,
        body.enabled,
        body.sync_interval_secs,
    )
    .await
    .map_err(map_store)?;
    if !ok {
        return Err(ApiError::NotFound);
    }
    let row = orbiteus_store::connectors::get(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(map_store)?
        .ok_or(ApiError::NotFound)?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.connector",
            Some(id),
            "update",
        )
        .await;
    Ok(Json(out(row)))
}

/// `DELETE /api/v2/admin/connectors/{id}`.
#[utoipa::path(delete, path = "/api/v2/admin/connectors/{id}", operation_id = "delete_api_v2_admin_connectors_id", tag = "admin", summary = "Delete connector", responses((status = 200, description = "ok")))]
pub async fn delete_connector(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let ok = orbiteus_store::connectors::delete(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(map_store)?;
    if !ok {
        return Err(ApiError::NotFound);
    }
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.connector",
            Some(id),
            "delete",
        )
        .await;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v2/admin/connectors/{id}/test`.
#[utoipa::path(post, path = "/api/v2/admin/connectors/{id}/test", operation_id = "post_api_v2_admin_connectors_id_test", tag = "admin", summary = "Test connector", responses((status = 200, description = "ok")))]
pub async fn test_connector(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row = orbiteus_store::connectors::get(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(map_store)?
        .ok_or(ApiError::NotFound)?;
    match orbiteus_connectors::execute_health(
        &state.cfg,
        &state.connectors,
        &state.http,
        &row,
        &user.principal.request_id,
    )
    .await
    {
        Ok(()) => Ok(Json(json!({ "ok": true }))),
        Err(e) => Ok(Json(json!({ "ok": false, "error": e.to_string() }))),
    }
}

/// `POST /api/v2/admin/connectors/{id}/sync`.
#[utoipa::path(post, path = "/api/v2/admin/connectors/{id}/sync", operation_id = "post_api_v2_admin_connectors_id_sync", tag = "admin", summary = "Sync connector", responses((status = 200, description = "ok")))]
pub async fn sync_connector(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row = orbiteus_store::connectors::get(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(map_store)?
        .ok_or(ApiError::NotFound)?;
    let mut redis = state.redis.clone();
    match orbiteus_connectors::run_instance(
        &state.sqlx,
        &mut redis,
        &state.cfg,
        &state.registry,
        &state.connectors,
        &state.http,
        &row,
    )
    .await
    {
        Ok(counts) => {
            let _ = orbiteus_store::connectors::set_sync_result(&state.sqlx, row.id, None).await;
            Ok(Json(json!({ "ok": true, "counts": counts })))
        }
        Err(e) => {
            let msg = e.to_string();
            let _ =
                orbiteus_store::connectors::set_sync_result(&state.sqlx, row.id, Some(&msg)).await;
            Err(ApiError::Internal(msg))
        }
    }
}
