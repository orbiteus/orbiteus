//! Principal from Bearer JWT, then cookie `orb_at`.

use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use axum_extra::extract::cookie::CookieJar;
use orbiteus_auth::jwt::{actor_from_claim, decode_access};
use orbiteus_core::{AuthMethod, Principal};
use sqlx::Row;
use uuid::Uuid;

use crate::error::ApiError;
use crate::state::AppState;

/// Authenticated request (cookie or access JWT).
#[derive(Clone)]
pub struct AuthUser {
    /// Kernel principal.
    pub principal: Principal,
    /// Session id from JWT `sid`.
    pub session_id: Option<Uuid>,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = parts
            .headers
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown")
            .to_string();
        let (token, auth) = if let Some(raw) = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
        {
            let Some(token) = bearer_token(raw) else {
                return Err(ApiError::Unauthenticated);
            };
            if token.starts_with("orb_pat_") {
                return Err(ApiError::Unauthenticated);
            }
            (token.to_string(), AuthMethod::Bearer)
        } else {
            let jar = CookieJar::from_headers(&parts.headers);
            let Some(c) = jar.get("orb_at") else {
                return Err(ApiError::Unauthenticated);
            };
            (c.value().to_string(), AuthMethod::Cookie)
        };
        let claims = decode_access(&state.cfg, &token).map_err(|_| ApiError::Unauthenticated)?;
        let row = sqlx::query(
            r#"
            SELECT u.active AS user_active, t.active AS tenant_active, u.is_superadmin
            FROM kernel_users u
            JOIN kernel_tenants t ON t.id = u.tenant_id
            WHERE u.id = $1 AND u.tenant_id = $2
            "#,
        )
        .bind(claims.sub)
        .bind(claims.tid)
        .fetch_optional(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        let Some(row) = row else {
            return Err(ApiError::Unauthenticated);
        };
        let user_active: bool = row.try_get("user_active").unwrap_or(false);
        let tenant_active: bool = row.try_get("tenant_active").unwrap_or(false);
        let is_superadmin: bool = row.try_get("is_superadmin").unwrap_or(false);
        if !user_active || !tenant_active {
            return Err(ApiError::Unauthenticated);
        }
        Ok(AuthUser {
            principal: Principal {
                user_id: claims.sub,
                tenant_id: claims.tid,
                actor: actor_from_claim(&claims.act),
                auth,
                is_superadmin,
                request_id,
            },
            session_id: claims.sid,
        })
    }
}

fn bearer_token(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.len() > 7 && value[..7].eq_ignore_ascii_case("Bearer ") {
        Some(value[7..].trim())
    } else {
        None
    }
}
