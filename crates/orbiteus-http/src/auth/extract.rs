//! Principal from PAT, Bearer JWT, then cookie `orb_at`.

use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use axum_extra::extract::cookie::CookieJar;
use orbiteus_auth::jwt::{actor_from_claim, decode_access};
use orbiteus_auth::refresh_hash;
use orbiteus_core::{Actor, AuthMethod, Principal};
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::ApiError;
use crate::state::AppState;

/// Authenticated request (cookie, access JWT, or PAT).
#[derive(Clone)]
pub struct AuthUser {
    /// Kernel principal.
    pub principal: Principal,
    /// Session id from JWT `sid`.
    pub session_id: Option<Uuid>,
}

/// Cookie session only (PAT/Bearer JWT rejected).
pub struct CookieSession(pub AuthUser);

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
        if let Some(raw) = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
        {
            let Some(token) = bearer_token(raw) else {
                return Err(ApiError::Unauthenticated);
            };
            if token.starts_with("orb_pat_") {
                let user = resolve_pat(state, parts.uri.path(), token, request_id).await?;
                charge_user(state, &user, parts.uri.path()).await?;
                return Ok(user);
            }
            let user = resolve_jwt(state, token, AuthMethod::Bearer, request_id).await?;
            charge_user(state, &user, parts.uri.path()).await?;
            return Ok(user);
        }
        let jar = CookieJar::from_headers(&parts.headers);
        let Some(c) = jar.get("orb_at") else {
            return Err(ApiError::Unauthenticated);
        };
        let user = resolve_jwt(state, c.value(), AuthMethod::Cookie, request_id).await?;
        charge_user(state, &user, parts.uri.path()).await?;
        Ok(user)
    }
}

async fn charge_user(state: &AppState, user: &AuthUser, path: &str) -> Result<(), ApiError> {
    crate::auth::ratelimit::hit(state, "user", &user.principal.user_id.to_string(), 600, 60)
        .await?;
    crate::auth::ratelimit::hit(
        state,
        "tenant",
        &user.principal.tenant_id.to_string(),
        6000,
        60,
    )
    .await?;
    if path.starts_with("/mcp") {
        crate::auth::ratelimit::hit(
            state,
            "mcp_user",
            &user.principal.user_id.to_string(),
            120,
            60,
        )
        .await?;
    }
    Ok(())
}

impl FromRequestParts<AppState> for CookieSession {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if user.principal.auth != AuthMethod::Cookie {
            return Err(ApiError::Unauthenticated);
        }
        Ok(CookieSession(user))
    }
}

async fn resolve_jwt(
    state: &AppState,
    token: &str,
    auth: AuthMethod,
    request_id: String,
) -> Result<AuthUser, ApiError> {
    let claims = decode_access(&state.cfg, token).map_err(|_| ApiError::Unauthenticated)?;
    let (active, tenant_active, is_superadmin) =
        load_user_flags(state, claims.sub, claims.tid).await?;
    if !active || !tenant_active {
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

async fn resolve_pat(
    state: &AppState,
    path: &str,
    token: &str,
    request_id: String,
) -> Result<AuthUser, ApiError> {
    let hash = refresh_hash(token);
    let row = sqlx::query(
        r#"
        SELECT id, tenant_id, user_id, expires_at, revoked_at
        FROM kernel_api_tokens
        WHERE token_hash = $1
        "#,
    )
    .bind(&hash)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let Some(row) = row else {
        return Err(ApiError::Unauthenticated);
    };
    let revoked: Option<OffsetDateTime> = row
        .try_get("revoked_at")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if revoked.is_some() {
        return Err(ApiError::Unauthenticated);
    }
    let expires: Option<OffsetDateTime> = row
        .try_get("expires_at")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if expires.is_some_and(|e| e < OffsetDateTime::now_utc()) {
        return Err(ApiError::Unauthenticated);
    }
    let user_id: Uuid = row
        .try_get("user_id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let tenant_id: Uuid = row
        .try_get("tenant_id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let token_id: Uuid = row
        .try_get("id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let (active, tenant_active, is_superadmin) = load_user_flags(state, user_id, tenant_id).await?;
    if !active || !tenant_active {
        return Err(ApiError::Unauthenticated);
    }
    sqlx::query(
        r#"
        UPDATE kernel_api_tokens
        SET last_used_at = now()
        WHERE id = $1
          AND (last_used_at IS NULL OR last_used_at < now() - interval '1 minute')
        "#,
    )
    .bind(token_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let actor = if path.starts_with("/mcp") {
        Actor::Ai
    } else {
        Actor::User
    };
    Ok(AuthUser {
        principal: Principal {
            user_id,
            tenant_id,
            actor,
            auth: AuthMethod::Pat,
            is_superadmin,
            request_id,
        },
        session_id: None,
    })
}

async fn load_user_flags(
    state: &AppState,
    user_id: Uuid,
    tenant_id: Uuid,
) -> Result<(bool, bool, bool), ApiError> {
    let row = sqlx::query(
        r#"
        SELECT u.active AS user_active, t.active AS tenant_active, u.is_superadmin
        FROM kernel_users u
        JOIN kernel_tenants t ON t.id = u.tenant_id
        WHERE u.id = $1 AND u.tenant_id = $2
        "#,
    )
    .bind(user_id)
    .bind(tenant_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let Some(row) = row else {
        return Err(ApiError::Unauthenticated);
    };
    Ok((
        row.try_get("user_active").unwrap_or(false),
        row.try_get("tenant_active").unwrap_or(false),
        row.try_get("is_superadmin").unwrap_or(false),
    ))
}

fn bearer_token(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.len() > 7 && value[..7].eq_ignore_ascii_case("Bearer ") {
        Some(value[7..].trim())
    } else {
        None
    }
}
