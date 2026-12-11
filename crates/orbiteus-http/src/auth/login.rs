//! `POST /api/v2/auth/login`.

use axum::Json;
use axum::extract::State;
use axum_extra::extract::cookie::CookieJar;
use orbiteus_auth::jwt::AccessClaims;
use orbiteus_auth::password::{VerifyOutcome, dummy_verify, verify_password};
use orbiteus_auth::{create_session, encode_access, hash_password, random_csrf};
use orbiteus_core::{Actor, AuthMethod, Principal, new_id};
use orbiteus_store::audit::{AuditEntry, Outcome, record_standalone};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use super::cookies;
use super::meta::LoginMeta;
use super::ratelimit;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct LoginBody {
    email: String,
    password: String,
    #[serde(default)]
    totp_code: Option<String>,
    /// Optional tenant slug; mismatch is the same 401 as a bad password.
    #[serde(default)]
    tenant: Option<String>,
}

#[derive(Serialize)]
pub struct LoginOk {
    requires_totp: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<MeUser>,
}

#[derive(Serialize)]
pub struct MeUser {
    pub(crate) id: Uuid,
    pub(crate) email: String,
    pub(crate) name: String,
    pub(crate) tenant: MeTenant,
    pub(crate) roles: Vec<String>,
    pub(crate) is_superadmin: bool,
    pub(crate) language: String,
    pub(crate) timezone: String,
}

#[derive(Serialize)]
pub struct MeTenant {
    pub(crate) id: Uuid,
    pub(crate) slug: String,
    pub(crate) name: String,
}

struct LoadedUser {
    id: Uuid,
    tenant_id: Uuid,
    email: String,
    name: String,
    password_hash: String,
    is_superadmin: bool,
    active: bool,
    language: String,
    timezone: String,
    totp_enabled: bool,
    tenant_slug: String,
    tenant_name: String,
    tenant_active: bool,
}

/// Password login; sets cookies on success.
#[utoipa::path(post, path = "/api/v2/auth/login", operation_id = "post_api_v2_auth_login", tag = "auth", summary = "Login", responses((status = 200, description = "ok")))]
pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    meta: LoginMeta,
    Json(body): Json<LoginBody>,
) -> Result<(CookieJar, Json<LoginOk>), ApiError> {
    let ip = meta.ip;
    let ua = meta.user_agent;
    let request_id = meta.request_id;
    ratelimit::login_buckets(&state, &body.email, &ip).await?;

    let user = load_user(&state, &body.email).await?;
    let Some(user) = user else {
        dummy_verify(body.password.clone())
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        audit_login_failed(&state, None, None, &request_id, &body.email).await?;
        return Err(ApiError::InvalidCredentials);
    };
    if body
        .tenant
        .as_ref()
        .is_some_and(|slug| slug != &user.tenant_slug)
    {
        dummy_verify(body.password.clone())
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        audit_login_failed(&state, None, None, &request_id, &body.email).await?;
        return Err(ApiError::InvalidCredentials);
    }
    if !user.active || !user.tenant_active {
        dummy_verify(body.password)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        audit_login_failed(
            &state,
            Some(user.tenant_id),
            Some(user.id),
            &request_id,
            &body.email,
        )
        .await?;
        return Err(ApiError::Unauthenticated);
    }
    let outcome = verify_password(body.password.clone(), user.password_hash.clone())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    match outcome {
        VerifyOutcome::Invalid => {
            audit_login_failed(
                &state,
                Some(user.tenant_id),
                Some(user.id),
                &request_id,
                &body.email,
            )
            .await?;
            return Err(ApiError::InvalidCredentials);
        }
        VerifyOutcome::OkRehash => {
            let new_hash = hash_password(body.password)
                .await
                .map_err(|e| ApiError::Internal(e.to_string()))?;
            sqlx::query(
                "UPDATE kernel_users SET password_hash = $1, updated_at = now() WHERE id = $2",
            )
            .bind(&new_hash)
            .bind(user.id)
            .execute(&state.sqlx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        }
        VerifyOutcome::Ok => {}
    }
    if user.totp_enabled {
        let Some(code) = body.totp_code.as_deref() else {
            return Ok((
                jar,
                Json(LoginOk {
                    requires_totp: true,
                    user: None,
                }),
            ));
        };
        let ok = orbiteus_auth::totp::consume_second_factor(
            &state.sqlx,
            &state.cfg,
            user.id,
            &user.email,
            &state.cfg.identity.name,
            code,
        )
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        if !ok {
            audit_login_failed(
                &state,
                Some(user.tenant_id),
                Some(user.id),
                &request_id,
                &body.email,
            )
            .await?;
            return Err(ApiError::InvalidCredentials);
        }
    }

    let session = create_session(
        &state.sqlx,
        user.tenant_id,
        user.id,
        state.cfg.refresh_ttl_secs,
        Some(&ip),
        ua.as_deref(),
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let claims = AccessClaims {
        iss: state.cfg.public_url.clone(),
        sub: user.id,
        tid: user.tenant_id,
        sid: Some(session.id),
        act: "user".into(),
        iat: now,
        exp: now + state.cfg.access_ttl_secs as i64,
        jti: new_id(),
        cid: None,
    };
    let jwt = encode_access(&state.cfg, &claims).map_err(|e| ApiError::Internal(e.to_string()))?;
    let csrf = random_csrf();
    sqlx::query("UPDATE kernel_users SET last_login_at = now() WHERE id = $1")
        .bind(user.id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let principal = Principal {
        user_id: user.id,
        tenant_id: user.tenant_id,
        actor: Actor::User,
        auth: AuthMethod::Cookie,
        is_superadmin: user.is_superadmin,
        request_id: request_id.clone(),
    };
    record_standalone(
        &state.sqlx,
        AuditEntry {
            principal: &principal,
            object: Some("kernel.user"),
            record_id: Some(user.id),
            operation: "auth.login",
            action_id: None,
            outcome: Outcome::Ok,
            diff: None,
            metadata: serde_json::json!({}),
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let roles = load_roles(&state, user.tenant_id, user.id).await?;
    let jar = cookies::set_session(jar, &state.cfg, &jwt, &session.refresh_plain, &csrf);
    Ok((
        jar,
        Json(LoginOk {
            requires_totp: false,
            user: Some(MeUser {
                id: user.id,
                email: user.email,
                name: user.name,
                tenant: MeTenant {
                    id: user.tenant_id,
                    slug: user.tenant_slug,
                    name: user.tenant_name,
                },
                roles,
                is_superadmin: user.is_superadmin,
                language: user.language,
                timezone: user.timezone,
            }),
        }),
    ))
}

pub(crate) async fn load_roles(
    state: &AppState,
    tenant_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<String>, ApiError> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT role_code FROM kernel_user_roles WHERE tenant_id = $1 AND user_id = $2",
    )
    .bind(tenant_id)
    .bind(user_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(rows.into_iter().map(|r| r.0).collect())
}

async fn load_user(state: &AppState, email: &str) -> Result<Option<LoadedUser>, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT u.id, u.tenant_id, u.email, u.name, u.password_hash, u.is_superadmin,
               u.active, u.language, u.timezone, u.totp_enabled,
               t.slug AS tenant_slug, t.name AS tenant_name, t.active AS tenant_active
        FROM kernel_users u
        JOIN kernel_tenants t ON t.id = u.tenant_id
        WHERE lower(u.email) = lower($1)
        "#,
    )
    .bind(email)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let Some(row) = row else {
        return Ok(None);
    };
    Ok(Some(LoadedUser {
        id: row
            .try_get("id")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        tenant_id: row
            .try_get("tenant_id")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        email: row
            .try_get("email")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        name: row
            .try_get("name")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        password_hash: row
            .try_get("password_hash")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        is_superadmin: row
            .try_get("is_superadmin")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        active: row
            .try_get("active")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        language: row
            .try_get("language")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        timezone: row
            .try_get("timezone")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        totp_enabled: row
            .try_get("totp_enabled")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        tenant_slug: row
            .try_get("tenant_slug")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        tenant_name: row
            .try_get("tenant_name")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        tenant_active: row
            .try_get("tenant_active")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
    }))
}

async fn audit_login_failed(
    state: &AppState,
    tenant_id: Option<Uuid>,
    user_id: Option<Uuid>,
    request_id: &str,
    email: &str,
) -> Result<(), ApiError> {
    let principal = Principal {
        user_id: user_id.unwrap_or(Uuid::nil()),
        tenant_id: tenant_id.unwrap_or(Uuid::nil()),
        actor: Actor::User,
        auth: AuthMethod::Cookie,
        is_superadmin: false,
        request_id: request_id.into(),
    };
    record_standalone(
        &state.sqlx,
        AuditEntry {
            principal: &principal,
            object: Some("kernel.user"),
            record_id: user_id,
            operation: "auth.login_failed",
            action_id: None,
            outcome: Outcome::Denied,
            diff: None,
            metadata: serde_json::json!({ "email": email }),
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))
}

pub(crate) use MeTenant as SharedMeTenant;
pub(crate) use MeUser as SharedMeUser;
