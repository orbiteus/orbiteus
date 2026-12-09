//! `/auth/me`, logout, change password.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum_extra::extract::cookie::CookieJar;
use orbiteus_auth::password::{MIN_PASSWORD_LEN, VerifyOutcome, hash_password, verify_password};
use orbiteus_auth::{family_of, revoke_family};
use orbiteus_core::{FieldError, Principal};
use orbiteus_store::audit::{AuditEntry, Outcome, record_standalone};
use serde::Deserialize;
use sqlx::Row;

use super::cookies;
use super::extract::AuthUser;
use super::login::{SharedMeTenant, SharedMeUser, load_roles};
use crate::error::ApiError;
use crate::state::AppState;

/// `GET /api/v2/auth/me`.
#[utoipa::path(get, path = "/api/v2/auth/me", operation_id = "get_api_v2_auth_me", tag = "auth", summary = "Current user", responses((status = 200, description = "ok")))]
pub async fn me(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<SharedMeUser>, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT u.email, u.name, u.is_superadmin, u.language, u.timezone,
               t.id AS tenant_id, t.slug, t.name AS tenant_name
        FROM kernel_users u
        JOIN kernel_tenants t ON t.id = u.tenant_id
        WHERE u.id = $1
        "#,
    )
    .bind(user.principal.user_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::Unauthenticated)?;
    let roles = load_roles(&state, user.principal.tenant_id, user.principal.user_id).await?;
    Ok(Json(SharedMeUser {
        id: user.principal.user_id,
        email: row
            .try_get("email")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        name: row
            .try_get("name")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        tenant: SharedMeTenant {
            id: row
                .try_get("tenant_id")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            slug: row
                .try_get("slug")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
            name: row
                .try_get("tenant_name")
                .map_err(|e| ApiError::Internal(e.to_string()))?,
        },
        roles,
        is_superadmin: row
            .try_get("is_superadmin")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        language: row
            .try_get("language")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        timezone: row
            .try_get("timezone")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
    }))
}

#[derive(Deserialize)]
pub struct PatchMeBody {
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
}

/// `PATCH /api/v2/auth/me`.
#[utoipa::path(patch, path = "/api/v2/auth/me", operation_id = "patch_api_v2_auth_me", tag = "auth", summary = "Update language or timezone", responses((status = 200, description = "ok")))]
pub async fn patch_me(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<PatchMeBody>,
) -> Result<Json<SharedMeUser>, ApiError> {
    if body.language.is_none() && body.timezone.is_none() {
        return me(State(state), user).await;
    }
    if let Some(lang) = &body.language
        && lang != "en"
        && lang != "pl"
        && lang != "de"
        && lang != "fr"
    {
        return Err(ApiError::Validation(vec![FieldError {
            pointer: "/language".into(),
            message: "must be en, pl, de, or fr".into(),
        }]));
    }
    sqlx::query(
        r#"
        UPDATE kernel_users SET
          language = COALESCE($1, language),
          timezone = COALESCE($2, timezone),
          updated_at = now()
        WHERE id = $3
        "#,
    )
    .bind(body.language.as_deref())
    .bind(body.timezone.as_deref())
    .bind(user.principal.user_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    me(State(state), user).await
}

/// `POST /api/v2/auth/logout`.
#[utoipa::path(post, path = "/api/v2/auth/logout", operation_id = "post_api_v2_auth_logout", tag = "auth", summary = "Logout", responses((status = 200, description = "ok")))]
pub async fn logout(
    State(state): State<AppState>,
    user: AuthUser,
    jar: CookieJar,
) -> Result<(CookieJar, StatusCode), ApiError> {
    if user.principal.auth == orbiteus_core::AuthMethod::Cookie
        && let Some(sid) = user.session_id
        && let Some(family) = family_of(&state.sqlx, sid)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?
    {
        revoke_family(&state.sqlx, family)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        audit_op(&state, &user.principal, "auth.logout", Outcome::Ok).await?;
    }
    let jar = cookies::clear_session(jar, &state.cfg);
    Ok((jar, StatusCode::NO_CONTENT))
}

#[derive(Deserialize)]
pub struct PasswordBody {
    current_password: String,
    new_password: String,
}

/// `POST /api/v2/auth/password`.
#[utoipa::path(post, path = "/api/v2/auth/password", operation_id = "post_api_v2_auth_password", tag = "auth", summary = "Change password", responses((status = 200, description = "ok")))]
pub async fn change_password(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<PasswordBody>,
) -> Result<StatusCode, ApiError> {
    if body.new_password.len() < MIN_PASSWORD_LEN {
        return Err(ApiError::Validation(vec![FieldError {
            pointer: "/new_password".into(),
            message: format!("must be at least {MIN_PASSWORD_LEN} characters"),
        }]));
    }
    let stored: String = sqlx::query_scalar("SELECT password_hash FROM kernel_users WHERE id = $1")
        .bind(user.principal.user_id)
        .fetch_optional(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::Unauthenticated)?;
    let outcome = verify_password(body.current_password.clone(), stored)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if outcome == VerifyOutcome::Invalid {
        return Err(ApiError::InvalidCredentials);
    }
    let new_hash = hash_password(body.new_password)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query("UPDATE kernel_users SET password_hash = $1, updated_at = now() WHERE id = $2")
        .bind(&new_hash)
        .bind(user.principal.user_id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn audit_op(
    state: &AppState,
    principal: &Principal,
    operation: &'static str,
    outcome: Outcome,
) -> Result<(), ApiError> {
    record_standalone(
        &state.sqlx,
        AuditEntry {
            principal,
            object: Some("kernel.user"),
            record_id: Some(principal.user_id),
            operation,
            action_id: None,
            outcome,
            diff: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))
}
