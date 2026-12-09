//! Outbound webhooks (F7).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use hmac::{Hmac, KeyInit, Mac};
use orbiteus_core::new_id;
use rand::Rng;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::Row;
use uuid::Uuid;

use crate::admin::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct CreateBody {
    name: String,
    url: String,
    events: Vec<String>,
    #[serde(default)]
    fields: Option<Vec<String>>,
    #[serde(default)]
    emit_on_sync: bool,
}

/// List webhooks (secret omitted).
#[utoipa::path(get, path = "/api/v2/admin/webhooks", operation_id = "get_api_v2_admin_webhooks", tag = "admin", summary = "List webhooks", responses((status = 200, description = "ok")))]
pub async fn list(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, name, url, events, enabled, emit_on_sync FROM kernel_webhooks WHERE tenant_id = $1 ORDER BY name",
    )
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "name": r.get::<String, _>("name"),
                "url": r.get::<String, _>("url"),
                "events": r.get::<Vec<String>, _>("events"),
                "enabled": r.get::<bool, _>("enabled"),
                "emit_on_sync": r.get::<bool, _>("emit_on_sync"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Create webhook; returns HMAC secret once.
#[utoipa::path(post, path = "/api/v2/admin/webhooks", operation_id = "post_api_v2_admin_webhooks", tag = "admin", summary = "Create webhook", responses((status = 200, description = "ok")))]
pub async fn create(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<CreateBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    if state.cfg.env == orbiteus_core::RuntimeEnv::Production && !body.url.starts_with("https://") {
        return Err(ApiError::Query("url must be https in production".into()));
    }
    let mut secret = [0u8; 32];
    rand::rng().fill_bytes(&mut secret);
    let enc = orbiteus_auth::crypto::encrypt(&state.cfg, &secret)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let id = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_webhooks (id, tenant_id, name, url, events, fields, secret_enc, emit_on_sync)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(&body.name)
    .bind(&body.url)
    .bind(&body.events)
    .bind(body.fields.as_deref())
    .bind(&enc)
    .bind(body.emit_on_sync)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.webhook",
            Some(id),
            "create",
        )
        .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": id,
            "secret": hex(secret),
        })),
    ))
}

#[derive(Deserialize)]
pub struct PatchBody {
    enabled: Option<bool>,
    url: Option<String>,
    events: Option<Vec<String>>,
}

/// Patch webhook.
#[utoipa::path(patch, path = "/api/v2/admin/webhooks/{id}", operation_id = "patch_api_v2_admin_webhooks_id", tag = "admin", summary = "Patch webhook", responses((status = 200, description = "ok")))]
pub async fn patch(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
    Json(body): Json<PatchBody>,
) -> Result<Json<Value>, ApiError> {
    sqlx::query(
        r#"
        UPDATE kernel_webhooks SET
          enabled = COALESCE($3, enabled),
          url = COALESCE($4, url),
          events = COALESCE($5, events)
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(body.enabled)
    .bind(&body.url)
    .bind(body.events.as_deref())
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.webhook",
            Some(id),
            "update",
        )
        .await;
    Ok(Json(json!({ "id": id })))
}

/// Delete webhook.
#[utoipa::path(delete, path = "/api/v2/admin/webhooks/{id}", operation_id = "delete_api_v2_admin_webhooks_id", tag = "admin", summary = "Delete webhook", responses((status = 200, description = "ok")))]
pub async fn delete(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM kernel_webhooks WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(user.principal.tenant_id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.webhook",
            Some(id),
            "delete",
        )
        .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Synthetic test POST.
#[utoipa::path(post, path = "/api/v2/admin/webhooks/{id}/test", operation_id = "post_api_v2_admin_webhooks_id_test", tag = "admin", summary = "Test webhook", responses((status = 200, description = "ok")))]
pub async fn test(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row =
        sqlx::query("SELECT url, secret_enc FROM kernel_webhooks WHERE id = $1 AND tenant_id = $2")
            .bind(id)
            .bind(user.principal.tenant_id)
            .fetch_optional(&state.sqlx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?
            .ok_or(ApiError::NotFound)?;
    let url: String = row
        .try_get("url")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let enc: Vec<u8> = row
        .try_get("secret_enc")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let secret = orbiteus_auth::crypto::decrypt(&state.cfg, &enc)
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let body = json!({
        "id": new_id(),
        "event": "webhook.test",
        "occurred_at": time::OffsetDateTime::now_utc().to_string(),
        "tenant": user.principal.tenant_id,
    });
    let raw = serde_json::to_vec(&body).unwrap_or_default();
    let ts = time::OffsetDateTime::now_utc().unix_timestamp().to_string();
    let sig = sign(&secret, &ts, &raw);
    let started = std::time::Instant::now();
    let resp = state
        .http
        .post(&url)
        .header("X-Orbiteus-Event", "webhook.test")
        .header("X-Orbiteus-Timestamp", &ts)
        .header("X-Orbiteus-Signature", format!("sha256={sig}"))
        .header("content-type", "application/json")
        .body(raw)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await;
    let ms = started.elapsed().as_millis();
    match resp {
        Ok(r) => Ok(Json(
            json!({ "status": r.status().as_u16(), "latency_ms": ms }),
        )),
        Err(e) => Ok(Json(json!({ "error": e.to_string(), "latency_ms": ms }))),
    }
}

/// HMAC-SHA256 hex of `timestamp + "." + body`.
pub fn sign(secret: &[u8], ts: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("hmac key");
    mac.update(ts.as_bytes());
    mac.update(b".");
    mac.update(body);
    hex(mac.finalize().into_bytes())
}

fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Last 100 outbox rows for this webhook.
#[utoipa::path(get, path = "/api/v2/admin/webhooks/{id}/deliveries", operation_id = "get_api_v2_admin_webhooks_id_deliveries", tag = "admin", summary = "Webhook deliveries", responses((status = 200, description = "ok")))]
pub async fn deliveries(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        r#"
        SELECT id, status, attempts, payload, created_at
        FROM kernel_outbox
        WHERE tenant_id = $1 AND kind = 'webhook.deliver'
          AND payload->>'webhook_id' = $2
        ORDER BY created_at DESC
        LIMIT 100
        "#,
    )
    .bind(user.principal.tenant_id)
    .bind(id.to_string())
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "status": r.get::<String, _>("status"),
                "attempts": r.get::<i32, _>("attempts"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Enqueue matching webhooks in the mutation transaction.
pub async fn enqueue_event(
    tx: &mut orbiteus_store::PgTransaction<'_>,
    tenant_id: Uuid,
    event: &str,
    object: &str,
    record_id: Uuid,
    data: Value,
    changed: &[String],
) -> Result<(), ApiError> {
    let hooks = sqlx::query(
        "SELECT id, events, fields, url FROM kernel_webhooks WHERE tenant_id = $1 AND enabled",
    )
    .bind(tenant_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    for h in hooks {
        let events: Vec<String> = h.try_get("events").unwrap_or_default();
        if !event_matches(&events, event) {
            continue;
        }
        let fields: Option<Vec<String>> = h.try_get("fields").ok();
        if event.ends_with(".updated")
            && let Some(f) = &fields
            && !f.is_empty()
            && !changed.iter().any(|c| f.iter().any(|x| x == c))
        {
            continue;
        }
        let id: Uuid = h
            .try_get("id")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        let url: String = h
            .try_get("url")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        let body = json!({
            "id": new_id(),
            "event": event,
            "occurred_at": time::OffsetDateTime::now_utc().to_string(),
            "object": object,
            "record_id": record_id,
            "data": data,
            "changed": changed,
            "webhook_id": id,
            "url": url,
        });
        orbiteus_store::enqueue(tx, tenant_id, "webhook.deliver", body, None)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    Ok(())
}

fn event_matches(patterns: &[String], event: &str) -> bool {
    patterns.iter().any(|p| {
        p == "*" || p == event || (p.ends_with(".*") && event.starts_with(p.trim_end_matches('*')))
    })
}

/// Worker delivery.
pub async fn deliver(
    http: &reqwest::Client,
    cfg: &orbiteus_core::Config,
    url: &str,
    secret: &[u8],
    event: &str,
    body: &[u8],
) -> Result<(), String> {
    let _ = cfg;
    let ts = time::OffsetDateTime::now_utc().unix_timestamp().to_string();
    let sig = sign(secret, &ts, body);
    let resp = http
        .post(url)
        .header("X-Orbiteus-Event", event)
        .header("X-Orbiteus-Timestamp", &ts)
        .header("X-Orbiteus-Signature", format!("sha256={sig}"))
        .header("content-type", "application/json")
        .body(body.to_vec())
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("webhook status {}", resp.status()))
    }
}
