//! Compiled grant matrix and row-filter rules.

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

/// `GET /api/v2/admin/access`.
pub async fn list_access(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let items: Vec<Value> = state
        .policies
        .grant_matrix()
        .into_iter()
        .map(|(role, object, ops)| json!({ "role": role, "object": object, "ops": ops }))
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// `GET /api/v2/admin/rules`.
pub async fn list_rules(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let items: Vec<Value> = state
        .policies
        .rule_summaries()
        .into_iter()
        .map(|(role, object, op)| json!({ "role": role, "object": object, "op": op }))
        .collect();
    Ok(Json(json!({ "items": items })))
}
