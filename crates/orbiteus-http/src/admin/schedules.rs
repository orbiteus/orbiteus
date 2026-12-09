//! Schedule overrides (F6).

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

/// Combined module defaults + overrides.
#[utoipa::path(get, path = "/api/v2/admin/schedules", operation_id = "get_api_v2_admin_schedules", tag = "admin", summary = "List schedules", responses((status = 200, description = "ok")))]
pub async fn list(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let mut items = Vec::new();
    for m in state.registry.modules.values() {
        for s in &m.actions.schedule {
            if let Some(id) = s.get("id").and_then(|v| v.as_str()) {
                items.push(json!({
                    "schedule_id": id,
                    "action": s.get("action").and_then(|v| v.as_str()),
                    "cron": s.get("cron").and_then(|v| v.as_str()),
                    "timezone": s.get("timezone").and_then(|v| v.as_str()),
                    "enabled": s.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
                }));
            }
        }
    }
    let rows = sqlx::query(
        "SELECT schedule_id, enabled, cron, last_status, next_run_at FROM kernel_schedules WHERE tenant_id = $1",
    )
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    for r in rows {
        let id: String = r.try_get("schedule_id").unwrap_or_default();
        if let Some(item) = items.iter_mut().find(|v| v["schedule_id"] == id) {
            item["enabled"] = json!(r.get::<bool, _>("enabled"));
            if let Ok(c) = r.try_get::<Option<String>, _>("cron") {
                item["cron_override"] = json!(c);
            }
            item["last_status"] = json!(r.get::<Option<String>, _>("last_status"));
        }
    }
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
pub struct Patch {
    enabled: Option<bool>,
    cron: Option<String>,
    input: Option<Value>,
}

/// Patch override.
#[utoipa::path(patch, path = "/api/v2/admin/schedules/{id}", operation_id = "patch_api_v2_admin_schedules_id", tag = "admin", summary = "Patch schedule", responses((status = 200, description = "ok")))]
pub async fn patch(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<String>,
    Json(body): Json<Patch>,
) -> Result<Json<Value>, ApiError> {
    sqlx::query(
        r#"
        INSERT INTO kernel_schedules (tenant_id, schedule_id, enabled, cron, input)
        VALUES ($1,$2, COALESCE($3, true), $4, $5)
        ON CONFLICT (tenant_id, schedule_id) DO UPDATE SET
          enabled = COALESCE($3, kernel_schedules.enabled),
          cron = COALESCE($4, kernel_schedules.cron),
          input = COALESCE($5, kernel_schedules.input)
        "#,
    )
    .bind(user.principal.tenant_id)
    .bind(&id)
    .bind(body.enabled)
    .bind(&body.cron)
    .bind(&body.input)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(json!({ "schedule_id": id })))
}

/// Run now: enqueue `schedule.run`.
#[utoipa::path(post, path = "/api/v2/admin/schedules/{id}/run", operation_id = "post_api_v2_admin_schedules_id_run", tag = "admin", summary = "Run schedule", responses((status = 200, description = "ok")))]
pub async fn run_now(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let mut action = String::new();
    for m in state.registry.modules.values() {
        for s in &m.actions.schedule {
            if s.get("id").and_then(|v| v.as_str()) == Some(id.as_str()) {
                action = s
                    .get("action")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
            }
        }
    }
    if action.is_empty() {
        return Err(ApiError::NotFound);
    }
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let oid = orbiteus_store::enqueue(
        &mut tx,
        user.principal.tenant_id,
        "schedule.run",
        json!({ "schedule_id": id, "action": action, "input": {} }),
        None,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(
        json!({ "schedule_id": id, "queued": true, "outbox_id": oid }),
    ))
}
