//! TOTP enroll / confirm / disable.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use orbiteus_auth::password::{VerifyOutcome, verify_password};
use orbiteus_auth::totp::{
    consume_second_factor, generate_recovery_codes, new_secret, open_secret, seal_secret,
    verify_code,
};
use orbiteus_core::new_id;
use serde::Deserialize;
use serde::Serialize;
use sqlx::Row;

use super::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize)]
pub struct EnrollOut {
    secret_base32: String,
    otpauth_url: String,
}

/// `POST /api/v2/auth/totp/enroll`.
#[utoipa::path(post, path = "/api/v2/auth/totp/enroll", operation_id = "post_api_v2_auth_totp_enroll", tag = "auth", summary = "TOTP enroll", responses((status = 200, description = "ok")))]
pub async fn enroll(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<EnrollOut>, ApiError> {
    let enabled: bool = sqlx::query_scalar("SELECT totp_enabled FROM kernel_users WHERE id = $1")
        .bind(user.principal.user_id)
        .fetch_one(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if enabled {
        return Err(ApiError::Unique("TOTP already enabled".into()));
    }
    let email: String = sqlx::query_scalar("SELECT email FROM kernel_users WHERE id = $1")
        .bind(user.principal.user_id)
        .fetch_one(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let (secret, url) = new_secret(&state.cfg.identity.name, &email)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let enc = seal_secret(&state.cfg, &secret).map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query("UPDATE kernel_users SET totp_secret_enc = $1, totp_enabled = false, updated_at = now() WHERE id = $2")
        .bind(&enc)
        .bind(user.principal.user_id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(EnrollOut {
        secret_base32: secret,
        otpauth_url: url,
    }))
}

#[derive(Deserialize)]
pub struct ConfirmBody {
    code: String,
}

#[derive(Serialize)]
pub struct ConfirmOut {
    recovery_codes: Vec<String>,
}

/// `POST /api/v2/auth/totp/confirm`.
#[utoipa::path(post, path = "/api/v2/auth/totp/confirm", operation_id = "post_api_v2_auth_totp_confirm", tag = "auth", summary = "TOTP confirm", responses((status = 200, description = "ok")))]
pub async fn confirm(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<ConfirmBody>,
) -> Result<Json<ConfirmOut>, ApiError> {
    let row =
        sqlx::query("SELECT email, totp_secret_enc, totp_enabled FROM kernel_users WHERE id = $1")
            .bind(user.principal.user_id)
            .fetch_one(&state.sqlx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
    let enabled: bool = row
        .try_get("totp_enabled")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if enabled {
        return Err(ApiError::Unique("TOTP already enabled".into()));
    }
    let blob: Option<Vec<u8>> = row
        .try_get("totp_secret_enc")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let Some(blob) = blob else {
        return Err(ApiError::Validation(vec![orbiteus_core::FieldError {
            pointer: "/code".into(),
            message: "enroll first".into(),
        }]));
    };
    let email: String = row
        .try_get("email")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let b32 = open_secret(&state.cfg, &blob).map_err(|e| ApiError::Internal(e.to_string()))?;
    if !verify_code(&b32, &state.cfg.identity.name, &email, &body.code)
        .map_err(|e| ApiError::Internal(e.to_string()))?
    {
        return Err(ApiError::InvalidCredentials);
    }
    let (plain, hashes) =
        generate_recovery_codes().map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query("DELETE FROM kernel_recovery_codes WHERE user_id = $1")
        .bind(user.principal.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    for h in &hashes {
        sqlx::query("INSERT INTO kernel_recovery_codes (id, user_id, code_hash) VALUES ($1,$2,$3)")
            .bind(new_id())
            .bind(user.principal.user_id)
            .bind(h)
            .execute(&mut *tx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    sqlx::query("UPDATE kernel_users SET totp_enabled = true, updated_at = now() WHERE id = $1")
        .bind(user.principal.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(ConfirmOut {
        recovery_codes: plain,
    }))
}

#[derive(Deserialize)]
pub struct DisableBody {
    password: String,
    code: String,
}

/// `POST /api/v2/auth/totp/disable`.
#[utoipa::path(post, path = "/api/v2/auth/totp/disable", operation_id = "post_api_v2_auth_totp_disable", tag = "auth", summary = "TOTP disable", responses((status = 200, description = "ok")))]
pub async fn disable(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<DisableBody>,
) -> Result<StatusCode, ApiError> {
    let row = sqlx::query("SELECT email, password_hash FROM kernel_users WHERE id = $1")
        .bind(user.principal.user_id)
        .fetch_one(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let hash: String = row
        .try_get("password_hash")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let email: String = row
        .try_get("email")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let pw = verify_password(body.password.clone(), hash)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if pw == VerifyOutcome::Invalid {
        return Err(ApiError::InvalidCredentials);
    }
    let ok = consume_second_factor(
        &state.sqlx,
        &state.cfg,
        user.principal.user_id,
        &email,
        &state.cfg.identity.name,
        &body.code,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !ok {
        return Err(ApiError::InvalidCredentials);
    }
    sqlx::query(
        "UPDATE kernel_users SET totp_enabled = false, totp_secret_enc = NULL, updated_at = now() WHERE id = $1",
    )
    .bind(user.principal.user_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query("DELETE FROM kernel_recovery_codes WHERE user_id = $1")
        .bind(user.principal.user_id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}
