//! Admin user CRUD.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use orbiteus_auth::password::{SSO_HASH, hash_password};
use orbiteus_core::{FieldError, new_id};
use orbiteus_store::audit::{AuditEntry, Outcome, record_standalone};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize)]
pub struct UserOut {
    id: Uuid,
    email: String,
    name: String,
    active: bool,
    is_superadmin: bool,
    language: String,
    timezone: String,
    roles: Vec<String>,
    companies: Vec<Uuid>,
    totp_enabled: bool,
    sso_only: bool,
    last_login_at: Option<String>,
    created_at: String,
    etag: String,
}

#[derive(Deserialize)]
pub struct CreateBody {
    email: String,
    name: String,
    password: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(default)]
    is_superadmin: bool,
}

#[derive(Deserialize)]
pub struct PatchBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    active: Option<bool>,
    #[serde(default)]
    password: Option<String>,
}

#[derive(Deserialize)]
pub struct RolesBody {
    roles: Vec<String>,
}

#[derive(Deserialize)]
pub struct CompaniesBody {
    companies: Vec<Uuid>,
}

/// `GET /api/v2/admin/users`.
#[utoipa::path(get, path = "/api/v2/admin/users", operation_id = "get_api_v2_admin_users", tag = "admin", summary = "List users", responses((status = 200, description = "ok")))]
pub async fn list_users(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Vec<UserOut>>, ApiError> {
    let ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM kernel_users WHERE tenant_id = $1 ORDER BY created_at")
            .bind(user.principal.tenant_id)
            .fetch_all(&state.sqlx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut out = Vec::new();
    for id in ids {
        out.push(load_user(&state, user.principal.tenant_id, id).await?);
    }
    Ok(Json(out))
}

/// `GET /api/v2/admin/users/{id}`.
#[utoipa::path(get, path = "/api/v2/admin/users/{id}", operation_id = "get_api_v2_admin_users_id", tag = "admin", summary = "Get user", responses((status = 200, description = "ok")))]
pub async fn get_user(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let out = load_user(&state, user.principal.tenant_id, id).await?;
    Ok(user_with_etag(out))
}

/// `POST /api/v2/admin/users`.
#[utoipa::path(post, path = "/api/v2/admin/users", operation_id = "post_api_v2_admin_users", tag = "admin", summary = "Create user", responses((status = 200, description = "ok")))]
pub async fn create_user(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Json(body): Json<CreateBody>,
) -> Result<(StatusCode, Json<UserOut>), ApiError> {
    if body.is_superadmin && !admin.principal.is_superadmin {
        return Err(ApiError::Forbidden);
    }
    let hash = match body.password {
        Some(pw) if pw.len() >= 12 => hash_password(pw)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        Some(_) => {
            return Err(ApiError::Validation(vec![FieldError {
                pointer: "/password".into(),
                message: "must be at least 12 characters".into(),
            }]));
        }
        None => {
            if state.cfg.oidc.is_none() {
                return Err(ApiError::Validation(vec![FieldError {
                    pointer: "/password".into(),
                    message: "required unless OIDC is configured".into(),
                }]));
            }
            SSO_HASH.to_string()
        }
    };
    for role in &body.roles {
        if !state.policies.roles.contains(role) {
            return Err(ApiError::Validation(vec![FieldError {
                pointer: "/roles".into(),
                message: format!("unknown role `{role}`"),
            }]));
        }
    }
    let id = new_id();
    let lang = body.language.unwrap_or_else(|| "en".into());
    let tz = body.timezone.unwrap_or_else(|| "UTC".into());
    let res = sqlx::query(
        r#"
        INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin, language, timezone)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
        "#,
    )
    .bind(id)
    .bind(admin.principal.tenant_id)
    .bind(body.email.trim().to_lowercase())
    .bind(body.name.trim())
    .bind(&hash)
    .bind(body.is_superadmin)
    .bind(&lang)
    .bind(&tz)
    .execute(&state.sqlx)
    .await;
    if let Err(e) = res {
        if e.to_string().contains("kernel_users_email_uq") {
            return Err(ApiError::Unique("email already exists".into()));
        }
        return Err(ApiError::Internal(e.to_string()));
    }
    replace_roles(&state, admin.principal.tenant_id, id, &body.roles).await?;
    record_standalone(
        &state.sqlx,
        AuditEntry {
            principal: &admin.principal,
            object: Some("kernel.user"),
            record_id: Some(id),
            operation: "admin.user.create",
            action_id: None,
            outcome: Outcome::Ok,
            diff: None,
            metadata: serde_json::json!({"email": body.email}),
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(admin.principal.tenant_id, "kernel.user", Some(id), "create")
        .await;
    Ok((
        StatusCode::CREATED,
        Json(load_user(&state, admin.principal.tenant_id, id).await?),
    ))
}

/// `PATCH /api/v2/admin/users/{id}`.
#[utoipa::path(patch, path = "/api/v2/admin/users/{id}", operation_id = "patch_api_v2_admin_users_id", tag = "admin", summary = "Patch user", responses((status = 200, description = "ok")))]
pub async fn patch_user(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(body): Json<PatchBody>,
) -> Result<impl IntoResponse, ApiError> {
    let existing = load_user(&state, admin.principal.tenant_id, id).await?;
    if let Some(expected) = if_match(&headers)? {
        let current = orbiteus_store::objects::parse_etag(&existing.etag)
            .ok_or_else(|| ApiError::Internal("user etag".into()))?;
        if expected != current {
            return Err(ApiError::Precondition {
                etag: existing.etag,
            });
        }
    }
    if body.active == Some(false) && id == admin.principal.user_id {
        return Err(ApiError::Validation(vec![FieldError {
            pointer: "/active".into(),
            message: "cannot deactivate yourself".into(),
        }]));
    }
    let name = body.name.unwrap_or(existing.name);
    let language = body.language.unwrap_or(existing.language);
    let timezone = body.timezone.unwrap_or(existing.timezone);
    let active = body.active.unwrap_or(existing.active);
    sqlx::query(
        "UPDATE kernel_users SET name=$1, language=$2, timezone=$3, active=$4, updated_at=now() WHERE id=$5 AND tenant_id=$6",
    )
    .bind(&name)
    .bind(&language)
    .bind(&timezone)
    .bind(active)
    .bind(id)
    .bind(admin.principal.tenant_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    if let Some(pw) = body.password {
        if pw.len() < 12 {
            return Err(ApiError::Validation(vec![FieldError {
                pointer: "/password".into(),
                message: "must be at least 12 characters".into(),
            }]));
        }
        let hash = hash_password(pw)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        sqlx::query("UPDATE kernel_users SET password_hash=$1 WHERE id=$2")
            .bind(&hash)
            .bind(id)
            .execute(&state.sqlx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    if body.active == Some(false) {
        sqlx::query(
            "UPDATE kernel_sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        sqlx::query(
            "UPDATE kernel_api_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        sqlx::query(
            "UPDATE kernel_oauth_grants SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        state.pat_cache.invalidate_user(id);
    }
    record_standalone(
        &state.sqlx,
        AuditEntry {
            principal: &admin.principal,
            object: Some("kernel.user"),
            record_id: Some(id),
            operation: "admin.user.update",
            action_id: None,
            outcome: Outcome::Ok,
            diff: None,
            metadata: serde_json::json!({"active": active}),
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(admin.principal.tenant_id, "kernel.user", Some(id), "update")
        .await;
    Ok(user_with_etag(
        load_user(&state, admin.principal.tenant_id, id).await?,
    ))
}

fn if_match(headers: &HeaderMap) -> Result<Option<time::OffsetDateTime>, ApiError> {
    let Some(v) = headers.get(header::IF_MATCH) else {
        return Ok(None);
    };
    let s = v
        .to_str()
        .map_err(|_| ApiError::Query("If-Match is not valid".into()))?;
    orbiteus_store::objects::parse_etag(s)
        .ok_or_else(|| ApiError::Query("If-Match is not a valid ETag".into()))
        .map(Some)
}

fn user_with_etag(out: UserOut) -> impl IntoResponse {
    let etag = out.etag.clone();
    ([(header::ETAG, etag)], Json(out))
}

/// `PUT /api/v2/admin/users/{id}/roles`.
#[utoipa::path(put, path = "/api/v2/admin/users/{id}/roles", operation_id = "put_api_v2_admin_users_id_roles", tag = "admin", summary = "Replace roles", responses((status = 200, description = "ok")))]
pub async fn put_roles(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<Uuid>,
    Json(body): Json<RolesBody>,
) -> Result<Json<UserOut>, ApiError> {
    let _ = load_user(&state, admin.principal.tenant_id, id).await?;
    for role in &body.roles {
        if !state.policies.roles.contains(role) {
            return Err(ApiError::Validation(vec![FieldError {
                pointer: "/roles".into(),
                message: format!("unknown role `{role}`"),
            }]));
        }
    }
    replace_roles(&state, admin.principal.tenant_id, id, &body.roles).await?;
    state
        .role_cache
        .invalidate(admin.principal.tenant_id, id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(admin.principal.tenant_id, "kernel.user", Some(id), "update")
        .await;
    load_user(&state, admin.principal.tenant_id, id)
        .await
        .map(Json)
}

/// `PUT /api/v2/admin/users/{id}/companies`.
#[utoipa::path(put, path = "/api/v2/admin/users/{id}/companies", operation_id = "put_api_v2_admin_users_id_companies", tag = "admin", summary = "Replace companies", responses((status = 200, description = "ok")))]
pub async fn put_companies(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<Uuid>,
    Json(body): Json<CompaniesBody>,
) -> Result<Json<UserOut>, ApiError> {
    let _ = load_user(&state, admin.principal.tenant_id, id).await?;
    for company_id in &body.companies {
        let ok: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_base_company WHERE id = $1 AND tenant_id = $2 AND active",
        )
        .bind(company_id)
        .bind(admin.principal.tenant_id)
        .fetch_optional(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        if ok.is_none() {
            return Err(ApiError::Validation(vec![FieldError {
                pointer: "/companies".into(),
                message: format!("unknown company `{company_id}`"),
            }]));
        }
    }
    replace_companies(&state, admin.principal.tenant_id, id, &body.companies).await?;
    state
        .notify_object(admin.principal.tenant_id, "kernel.user", Some(id), "update")
        .await;
    load_user(&state, admin.principal.tenant_id, id)
        .await
        .map(Json)
}

async fn replace_companies(
    state: &AppState,
    tenant: Uuid,
    user: Uuid,
    companies: &[Uuid],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM kernel_user_companies WHERE tenant_id=$1 AND user_id=$2")
        .bind(tenant)
        .bind(user)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    for company_id in companies {
        sqlx::query(
            "INSERT INTO kernel_user_companies (tenant_id, user_id, company_id) VALUES ($1,$2,$3)",
        )
        .bind(tenant)
        .bind(user)
        .bind(company_id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    Ok(())
}

async fn replace_roles(
    state: &AppState,
    tenant: Uuid,
    user: Uuid,
    roles: &[String],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM kernel_user_roles WHERE tenant_id=$1 AND user_id=$2")
        .bind(tenant)
        .bind(user)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    for role in roles {
        sqlx::query(
            "INSERT INTO kernel_user_roles (tenant_id, user_id, role_code) VALUES ($1,$2,$3)",
        )
        .bind(tenant)
        .bind(user)
        .bind(role)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    Ok(())
}

async fn load_user(state: &AppState, tenant: Uuid, id: Uuid) -> Result<UserOut, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT id, email, name, active, is_superadmin, language, timezone, totp_enabled,
               password_hash, last_login_at, created_at, updated_at
        FROM kernel_users WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(id)
    .bind(tenant)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let hash: String = row
        .try_get("password_hash")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let created: OffsetDateTime = row
        .try_get("created_at")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let updated: OffsetDateTime = row
        .try_get("updated_at")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let last: Option<OffsetDateTime> = row
        .try_get("last_login_at")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT role_code FROM kernel_user_roles WHERE tenant_id=$1 AND user_id=$2 ORDER BY role_code",
    )
    .bind(tenant)
    .bind(id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let companies: Vec<Uuid> = sqlx::query_scalar(
        "SELECT company_id FROM kernel_user_companies WHERE tenant_id=$1 AND user_id=$2 ORDER BY company_id",
    )
    .bind(tenant)
    .bind(id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(UserOut {
        id: row
            .try_get("id")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        email: row
            .try_get("email")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        name: row
            .try_get("name")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        active: row
            .try_get("active")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        is_superadmin: row
            .try_get("is_superadmin")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        language: row
            .try_get("language")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        timezone: row
            .try_get("timezone")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        roles,
        companies,
        totp_enabled: row
            .try_get("totp_enabled")
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        sso_only: hash == SSO_HASH,
        last_login_at: last.and_then(|t| t.format(&Rfc3339).ok()),
        created_at: created
            .format(&Rfc3339)
            .map_err(|e| ApiError::Internal(e.to_string()))?,
        etag: orbiteus_store::objects::etag_of(updated),
    })
}
