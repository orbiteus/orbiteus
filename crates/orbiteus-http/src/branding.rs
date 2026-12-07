//! Public white-label branding (chapter 40). Overlay is tenant-scoped.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use tokio::fs;

use crate::admin::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Serialize)]
pub struct BrandingOut {
    name: String,
    slug: String,
    accent: String,
    show_engine_badge: bool,
    logo_url: String,
}

#[derive(Deserialize)]
pub struct BrandingQ {
    #[serde(default)]
    slug: Option<String>,
}

/// `GET /api/v2/branding`.
pub async fn branding(
    State(state): State<AppState>,
    Query(q): Query<BrandingQ>,
) -> Json<BrandingOut> {
    let mut out = BrandingOut {
        name: state.cfg.identity.name.clone(),
        slug: state.cfg.identity.slug.clone(),
        accent: state.cfg.identity.accent.clone(),
        show_engine_badge: state.cfg.identity.show_engine_badge,
        logo_url: "/api/v2/branding/logo".into(),
    };
    if let Some(slug) = q.slug.as_deref().filter(|s| !s.is_empty())
        && let Ok(Some(v)) = overlay_for_slug(&state, slug).await
    {
        apply_overlay(&mut out, &v);
    }
    Json(out)
}

/// Admin GET overlay (merged with instance defaults).
pub async fn admin_get(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<BrandingOut>, ApiError> {
    let mut out = BrandingOut {
        name: state.cfg.identity.name.clone(),
        slug: state.cfg.identity.slug.clone(),
        accent: state.cfg.identity.accent.clone(),
        show_engine_badge: state.cfg.identity.show_engine_badge,
        logo_url: "/api/v2/branding/logo".into(),
    };
    if let Ok(Some(v)) = overlay_for_tenant(&state, user.principal.tenant_id).await {
        apply_overlay(&mut out, &v);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct PutBody {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    accent: Option<String>,
    #[serde(default)]
    show_engine_badge: Option<bool>,
}

/// Admin PUT overlay.
pub async fn admin_put(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<PutBody>,
) -> Result<Json<BrandingOut>, ApiError> {
    let value = serde_json::json!({
        "name": body.name,
        "accent": body.accent,
        "show_engine_badge": body.show_engine_badge,
    });
    sqlx::query(
        r#"
        INSERT INTO kernel_settings (tenant_id, key, value) VALUES ($1,'branding',$2)
        ON CONFLICT (tenant_id, key) DO UPDATE SET value = EXCLUDED.value
        "#,
    )
    .bind(user.principal.tenant_id)
    .bind(&value)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut out = BrandingOut {
        name: state.cfg.identity.name.clone(),
        slug: state.cfg.identity.slug.clone(),
        accent: state.cfg.identity.accent.clone(),
        show_engine_badge: state.cfg.identity.show_engine_badge,
        logo_url: "/api/v2/branding/logo".into(),
    };
    apply_overlay(&mut out, &value);
    Ok(Json(out))
}

fn apply_overlay(out: &mut BrandingOut, v: &Value) {
    if let Some(s) = v.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        out.name = s.to_string();
    }
    if let Some(s) = v.get("accent").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        out.accent = s.to_string();
    }
    if let Some(b) = v.get("show_engine_badge").and_then(Value::as_bool) {
        out.show_engine_badge = b;
    }
}

async fn overlay_for_slug(state: &AppState, slug: &str) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query(
        r#"
        SELECT s.value FROM kernel_settings s
        JOIN kernel_tenants t ON t.id = s.tenant_id
        WHERE t.slug = $1 AND s.key = 'branding'
        "#,
    )
    .bind(slug)
    .fetch_optional(&state.sqlx)
    .await
    .map(|r| r.and_then(|row| row.try_get("value").ok()))
}

async fn overlay_for_tenant(state: &AppState, tenant_id: uuid::Uuid) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query("SELECT value FROM kernel_settings WHERE tenant_id = $1 AND key = 'branding'")
        .bind(tenant_id)
        .fetch_optional(&state.sqlx)
        .await
        .map(|r| r.and_then(|row| row.try_get("value").ok()))
}

/// `GET /api/v2/branding/logo` — instance logo bytes, or 404.
pub async fn branding_logo(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let Some(path) = state.cfg.identity.logo.as_deref() else {
        return Err(ApiError::NotFound);
    };
    let bytes = fs::read(path).await.map_err(|_| ApiError::NotFound)?;
    let ctype = content_type(path);
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(ctype));
    Ok((StatusCode::OK, headers, bytes))
}

fn content_type(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".ico") {
        "image/x-icon"
    } else {
        "application/octet-stream"
    }
}

