//! Personal access tokens (`orb_pat_…`). Cookie session only.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orbiteus_auth::refresh_hash;
use orbiteus_core::new_id;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use super::extract::CookieSession;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct CreateBody {
    name: String,
    #[serde(default)]
    expires_in_days: Option<u32>,
}

#[derive(Serialize)]
pub struct Created {
    id: Uuid,
    token: String,
    prefix: String,
}

#[derive(Serialize)]
pub struct Listed {
    id: Uuid,
    name: String,
    prefix: String,
    created_at: String,
    last_used_at: Option<String>,
    expires_at: Option<String>,
}

/// `POST /api/v2/auth/tokens`.
#[utoipa::path(post, path = "/api/v2/auth/tokens", operation_id = "post_api_v2_auth_tokens", tag = "auth", summary = "Create PAT", responses((status = 200, description = "ok")))]
pub async fn create_token(
    State(state): State<AppState>,
    CookieSession(user): CookieSession,
    Json(body): Json<CreateBody>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    if body.name.trim().is_empty() {
        return Err(ApiError::Validation(vec![orbiteus_core::FieldError {
            pointer: "/name".into(),
            message: "is required".into(),
        }]));
    }
    let mut raw = [0u8; 32];
    rand::fill(&mut raw);
    let token = format!("orb_pat_{}", URL_SAFE_NO_PAD.encode(raw));
    let prefix: String = token.chars().take(12).collect();
    let hash = refresh_hash(&token);
    let id = new_id();
    let expires = body
        .expires_in_days
        .map(|d| OffsetDateTime::now_utc() + time::Duration::days(i64::from(d)));
    sqlx::query(
        r#"
        INSERT INTO kernel_api_tokens (
            id, tenant_id, user_id, name, prefix, token_hash, expires_at
        ) VALUES ($1,$2,$3,$4,$5,$6,$7)
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .bind(body.name.trim())
    .bind(&prefix)
    .bind(&hash)
    .bind(expires)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((StatusCode::CREATED, Json(Created { id, token, prefix })))
}

/// `GET /api/v2/auth/tokens`.
#[utoipa::path(get, path = "/api/v2/auth/tokens", operation_id = "get_api_v2_auth_tokens", tag = "auth", summary = "List PATs", responses((status = 200, description = "ok")))]
pub async fn list_tokens(
    State(state): State<AppState>,
    CookieSession(user): CookieSession,
) -> Result<Json<Vec<Listed>>, ApiError> {
    let rows = sqlx::query(
        r#"
        SELECT id, name, prefix, created_at, last_used_at, expires_at
        FROM kernel_api_tokens
        WHERE user_id = $1 AND tenant_id = $2 AND revoked_at IS NULL
        ORDER BY created_at DESC
        "#,
    )
    .bind(user.principal.user_id)
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut out = Vec::new();
    for row in rows {
        let created: OffsetDateTime = row
            .try_get("created_at")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        let last: Option<OffsetDateTime> = row
            .try_get("last_used_at")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        let exp: Option<OffsetDateTime> = row
            .try_get("expires_at")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        out.push(Listed {
            id: row
                .try_get("id")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            name: row
                .try_get("name")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            prefix: row
                .try_get("prefix")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            created_at: created
                .format(&time::format_description::well_known::Rfc3339)
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            last_used_at: last.and_then(|t| {
                t.format(&time::format_description::well_known::Rfc3339)
                    .ok()
            }),
            expires_at: exp.and_then(|t| {
                t.format(&time::format_description::well_known::Rfc3339)
                    .ok()
            }),
        });
    }
    Ok(Json(out))
}

/// `DELETE /api/v2/auth/tokens/{id}`.
#[utoipa::path(delete, path = "/api/v2/auth/tokens/{id}", operation_id = "delete_api_v2_auth_tokens_id", tag = "auth", summary = "Revoke PAT", responses((status = 200, description = "ok")))]
pub async fn revoke_token(
    State(state): State<AppState>,
    CookieSession(user): CookieSession,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let n = sqlx::query(
        r#"
        UPDATE kernel_api_tokens
        SET revoked_at = now()
        WHERE id = $1 AND user_id = $2 AND tenant_id = $3 AND revoked_at IS NULL
        "#,
    )
    .bind(id)
    .bind(user.principal.user_id)
    .bind(user.principal.tenant_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    state.pat_cache.invalidate_user(user.principal.user_id);
    Ok(StatusCode::NO_CONTENT)
}
