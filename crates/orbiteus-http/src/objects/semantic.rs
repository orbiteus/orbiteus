//! `POST …/semantic-search` (F17).

use axum::Json;
use axum::extract::{Path, State};
use orbiteus_rbac::Op;
use serde::Deserialize;
use serde_json::{Value, json};

use super::scope::to_sql;
use super::tenant;
use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct Body {
    query: String,
    #[serde(default)]
    limit: Option<i64>,
}

/// Search records that have `embed_fields`.
#[utoipa::path(post, path = "/api/v2/objects/{module}/{object}/semantic-search", operation_id = "post_api_v2_objects_module_object_semantic_search", tag = "objects", summary = "Semantic search", responses((status = 200, description = "ok")))]
pub async fn semantic_search(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object)): Path<(String, String)>,
    Json(body): Json<Body>,
) -> Result<Json<Value>, ApiError> {
    tenant::require(&state, user.principal.tenant_id, &module).await?;
    let Some((_, model)) = state.registry.object(&module, &object) else {
        return Err(ApiError::NotFound);
    };
    if model.embed_fields.is_empty() {
        return Err(ApiError::NotFound);
    }
    let key = format!("{module}.{object}");
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !state.policies.can(&user.principal, &roles, &key, Op::Read) {
        return Err(ApiError::Forbidden);
    }
    let _ = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Read),
        &user.principal,
        &roles,
    );
    if body.query.is_empty() || body.query.len() > 1000 {
        return Err(ApiError::Query("query must be 1..=1000 characters".into()));
    }
    let limit = body.limit.unwrap_or(8);
    let out = orbiteus_knowledge::search_records(
        &state.sqlx,
        &state.http,
        &state.cfg,
        user.principal.tenant_id,
        &key,
        &body.query,
        limit,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(serde_json::to_value(out).unwrap_or(json!({}))))
}
