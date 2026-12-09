//! Sequence counters (read-only).

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use sqlx::Row;

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

/// Current counters.
#[utoipa::path(get, path = "/api/v2/admin/sequences", operation_id = "get_api_v2_admin_sequences", tag = "admin", summary = "List sequences", responses((status = 200, description = "ok")))]
pub async fn list(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT object, field, period_key, next_value FROM kernel_sequences WHERE tenant_id = $1 ORDER BY object, field",
    )
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "object": r.get::<String, _>("object"),
                "field": r.get::<String, _>("field"),
                "period_key": r.get::<String, _>("period_key"),
                "next_value": r.get::<i64, _>("next_value"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}
