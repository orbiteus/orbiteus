//! Liveness and readiness.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;

/// Process is up.
pub async fn live() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

/// DB + Redis within 1 s.
pub async fn ready(State(state): State<AppState>) -> Result<(StatusCode, Json<Value>), ApiError> {
    state.ready_probe().await?;
    Ok((StatusCode::OK, Json(json!({ "db": "ok", "redis": "ok" }))))
}
