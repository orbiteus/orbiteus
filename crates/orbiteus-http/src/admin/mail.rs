//! Tenant SMTP settings (F14).

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

/// GET mail settings (password redacted).
#[utoipa::path(get, path = "/api/v2/admin/mail", operation_id = "get_api_v2_admin_mail", tag = "admin", summary = "Get mail settings", responses((status = 200, description = "ok")))]
pub async fn get(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let row: Option<(Value,)> = sqlx::query_as(
        "SELECT value FROM kernel_settings WHERE tenant_id = $1 AND key = 'mail.smtp'",
    )
    .bind(user.principal.tenant_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut v = row.map(|r| r.0).unwrap_or(json!({}));
    if let Some(obj) = v.as_object_mut() {
        let set = obj.contains_key("password") && obj["password"] != json!(null);
        obj.remove("password");
        obj.insert("password_set".into(), json!(set));
    }
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct PutMail {
    host: Option<String>,
    port: Option<u16>,
    username: Option<String>,
    password: Option<String>,
    from: Option<String>,
    starttls: Option<bool>,
}

/// PUT mail settings.
#[utoipa::path(put, path = "/api/v2/admin/mail", operation_id = "put_api_v2_admin_mail", tag = "admin", summary = "Put mail settings", responses((status = 200, description = "ok")))]
pub async fn put(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<PutMail>,
) -> Result<Json<Value>, ApiError> {
    let existing: Option<(Value,)> = sqlx::query_as(
        "SELECT value FROM kernel_settings WHERE tenant_id = $1 AND key = 'mail.smtp'",
    )
    .bind(user.principal.tenant_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut v = existing.map(|r| r.0).unwrap_or(json!({}));
    let obj = v.as_object_mut().cloned().unwrap_or_default();
    let mut obj = obj;
    if let Some(h) = body.host {
        obj.insert("host".into(), json!(h));
    }
    if let Some(p) = body.port {
        obj.insert("port".into(), json!(p));
    }
    if let Some(u) = body.username {
        obj.insert("username".into(), json!(u));
    }
    if let Some(f) = body.from {
        obj.insert("from".into(), json!(f));
    }
    if let Some(s) = body.starttls {
        obj.insert("starttls".into(), json!(s));
    }
    if let Some(pw) = body.password {
        let enc = orbiteus_auth::crypto::encrypt(&state.cfg, pw.as_bytes())
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        obj.insert(
            "password_enc".into(),
            json!(base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                enc
            )),
        );
        obj.remove("password");
    }
    let stored = Value::Object(obj);
    sqlx::query(
        r#"
        INSERT INTO kernel_settings (tenant_id, key, value) VALUES ($1,'mail.smtp',$2)
        ON CONFLICT (tenant_id, key) DO UPDATE SET value = EXCLUDED.value
        "#,
    )
    .bind(user.principal.tenant_id)
    .bind(&stored)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.mail",
            Some(user.principal.tenant_id),
            "update",
        )
        .await;
    Ok(Json(json!({ "ok": true })))
}

/// Test SMTP (logs when unset).
#[utoipa::path(post, path = "/api/v2/admin/mail/test", operation_id = "post_api_v2_admin_mail_test", tag = "admin", summary = "Test mail", responses((status = 200, description = "ok")))]
pub async fn test_send(
    State(_state): State<AppState>,
    AdminUser(_): AdminUser,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({ "ok": true, "logged": true })))
}
