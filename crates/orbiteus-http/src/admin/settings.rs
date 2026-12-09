//! Tenant settings.

use axum::Json;
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;
use orbiteus_core::FieldError;

const ALLOWED: &[&str] = &[
    "audit.retention_days",
    "mail.reply_to",
    "ai.monthly_token_budget",
];

#[derive(Serialize)]
pub struct SettingOut {
    key: String,
    value: Value,
}

#[derive(Deserialize)]
pub struct PutBody {
    value: Value,
}

/// `GET /api/v2/admin/settings`.
#[utoipa::path(get, path = "/api/v2/admin/settings", operation_id = "get_api_v2_admin_settings", tag = "admin", summary = "Settings", responses((status = 200, description = "ok")))]
pub async fn get_settings(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Vec<SettingOut>>, ApiError> {
    let rows = sqlx::query("SELECT key, value FROM kernel_settings WHERE tenant_id = $1")
        .bind(user.principal.tenant_id)
        .fetch_all(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(SettingOut {
            key: row
                .try_get("key")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            value: row
                .try_get("value")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
        });
    }
    Ok(Json(out))
}

/// `PUT /api/v2/admin/settings/{key}`.
#[utoipa::path(put, path = "/api/v2/admin/settings/{key}", operation_id = "put_api_v2_admin_settings_key", tag = "admin", summary = "Put setting", responses((status = 200, description = "ok")))]
pub async fn put_setting(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(key): Path<String>,
    Json(body): Json<PutBody>,
) -> Result<Json<SettingOut>, ApiError> {
    if !ALLOWED.contains(&key.as_str()) {
        return Err(ApiError::Validation(vec![FieldError {
            pointer: "/key".into(),
            message: "unknown settings key".into(),
        }]));
    }
    if key == "audit.retention_days" {
        match &body.value {
            Value::Null => {}
            Value::Number(n) if n.as_i64().is_some_and(|v| v >= 30) => {}
            _ => {
                return Err(ApiError::Validation(vec![FieldError {
                    pointer: "/value".into(),
                    message: "must be integer ≥ 30 or null".into(),
                }]));
            }
        }
    }
    if key == "ai.monthly_token_budget" {
        match &body.value {
            Value::Null => {}
            Value::Number(n) if n.as_i64().is_some_and(|v| v >= 1) => {}
            _ => {
                return Err(ApiError::Validation(vec![FieldError {
                    pointer: "/value".into(),
                    message: "must be integer ≥ 1 or null".into(),
                }]));
            }
        }
    }
    sqlx::query(
        r#"
        INSERT INTO kernel_settings (tenant_id, key, value) VALUES ($1,$2,$3)
        ON CONFLICT (tenant_id, key) DO UPDATE SET value = EXCLUDED.value
        "#,
    )
    .bind(user.principal.tenant_id)
    .bind(&key)
    .bind(&body.value)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.setting",
            Some(user.principal.tenant_id),
            "update",
        )
        .await;
    Ok(Json(SettingOut {
        key,
        value: body.value,
    }))
}
