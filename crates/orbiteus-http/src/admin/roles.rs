//! `GET /api/v2/admin/roles`.

use axum::Json;
use axum::extract::State;
use serde::Serialize;

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize)]
pub struct RoleOut {
    code: String,
    title: String,
}

/// List compiled roles.
pub async fn list_roles(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
) -> Result<Json<Vec<RoleOut>>, ApiError> {
    let mut out: Vec<RoleOut> = state
        .policies
        .role_titles
        .iter()
        .map(|(code, title)| RoleOut {
            code: code.clone(),
            title: title.clone(),
        })
        .collect();
    out.sort_by(|a, b| a.code.cmp(&b.code));
    Ok(Json(out))
}
