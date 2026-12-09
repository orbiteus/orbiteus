//! Password forgot/reset (F12).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use orbiteus_auth::{hash_password, refresh_hash};
use orbiteus_core::new_id;
use rand::Rng;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;

use crate::error::ApiError;
use crate::state::AppState;
use orbiteus_core::{Actor, AuthMethod, Principal};
use orbiteus_store::{AuditEntry, Outcome};

#[derive(Deserialize)]
pub struct Forgot {
    email: String,
}

/// Always 202.
#[utoipa::path(post, path = "/api/v2/auth/password/forgot", operation_id = "post_api_v2_auth_password_forgot", tag = "auth", summary = "Forgot password", responses((status = 200, description = "ok")))]
pub async fn forgot(
    State(state): State<AppState>,
    Json(body): Json<Forgot>,
) -> Result<StatusCode, ApiError> {
    let email = body.email.trim().to_ascii_lowercase();
    let row = sqlx::query(
        r#"
        SELECT u.id, u.tenant_id, u.active, u.password_hash
        FROM kernel_users u
        WHERE lower(u.email) = $1
        LIMIT 1
        "#,
    )
    .bind(&email)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    if let Some(row) = row {
        let active: bool = row.try_get("active").unwrap_or(false);
        let hash: String = row.try_get("password_hash").unwrap_or_default();
        let uid: uuid::Uuid = row
            .try_get("id")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        let tid: uuid::Uuid = row
            .try_get("tenant_id")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        let recent: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM kernel_password_resets WHERE user_id = $1 AND created_at > now() - interval '1 hour'",
        )
        .bind(uid)
        .fetch_one(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        if active && hash != orbiteus_auth::password::SSO_HASH && recent.0 < 3 {
            let mut raw = [0u8; 32];
            rand::rng().fill_bytes(&mut raw);
            let token = hex(&raw);
            let th = refresh_hash(&token);
            sqlx::query(
                "INSERT INTO kernel_password_resets (id, user_id, token_hash, expires_at) VALUES ($1,$2,$3, now() + interval '1 hour')",
            )
            .bind(new_id())
            .bind(uid)
            .bind(&th)
            .execute(&state.sqlx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
            let mut tx = state
                .sqlx
                .begin()
                .await
                .map_err(|e| ApiError::Internal(e.to_string()))?;
            let link = format!(
                "{}/reset/{token}",
                state.cfg.public_url.trim_end_matches('/')
            );
            let _ = orbiteus_store::enqueue(
                &mut tx,
                tid,
                "mail.send",
                json!({
                    "to": [email],
                    "subject": "Reset your password",
                    "text": format!("Reset your password: {link}"),
                }),
                None,
            )
            .await;
            let p = Principal {
                user_id: uid,
                tenant_id: tid,
                actor: Actor::System,
                auth: AuthMethod::Cookie,
                is_superadmin: false,
                request_id: new_id().to_string(),
            };
            let _ = orbiteus_store::record(
                &mut tx,
                AuditEntry {
                    principal: &p,
                    object: None,
                    record_id: Some(uid),
                    operation: "auth.password_reset_requested",
                    action_id: None,
                    outcome: Outcome::Ok,
                    diff: None,
                    metadata: json!({}),
                },
            )
            .await;
            let _ = tx.commit().await;
        }
    }
    Ok(StatusCode::ACCEPTED)
}

#[derive(Deserialize)]
pub struct Reset {
    token: String,
    password: String,
}

/// Consume token.
#[utoipa::path(post, path = "/api/v2/auth/password/reset", operation_id = "post_api_v2_auth_password_reset", tag = "auth", summary = "Reset password", responses((status = 200, description = "ok")))]
pub async fn reset(
    State(state): State<AppState>,
    Json(body): Json<Reset>,
) -> Result<StatusCode, ApiError> {
    if body.password.chars().count() < 12 {
        return Err(ApiError::Query(
            "password must be at least 12 characters".into(),
        ));
    }
    let th = refresh_hash(&body.token);
    let row = sqlx::query(
        "SELECT id, user_id, expires_at, used_at FROM kernel_password_resets WHERE token_hash = $1",
    )
    .bind(&th)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let Some(row) = row else {
        return Err(ApiError::ResetInvalid);
    };
    let used: Option<time::OffsetDateTime> = row.try_get("used_at").ok().flatten();
    let exp: time::OffsetDateTime = row
        .try_get("expires_at")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if used.is_some() || exp < time::OffsetDateTime::now_utc() {
        return Err(ApiError::ResetInvalid);
    }
    let uid: uuid::Uuid = row
        .try_get("user_id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let rid: uuid::Uuid = row
        .try_get("id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let hashed = hash_password(body.password.clone())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query("UPDATE kernel_users SET password_hash = $2 WHERE id = $1")
        .bind(uid)
        .bind(&hashed)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query("UPDATE kernel_password_resets SET used_at = now() WHERE id = $1")
        .bind(rid)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query(
        "UPDATE kernel_sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(uid)
    .execute(&state.sqlx)
    .await
    .ok();
    sqlx::query(
        "UPDATE kernel_api_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(uid)
    .execute(&state.sqlx)
    .await
    .ok();
    state.pat_cache.invalidate_user(uid);
    Ok(StatusCode::NO_CONTENT)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
