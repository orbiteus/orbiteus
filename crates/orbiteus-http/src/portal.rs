//! Share links and portal (F11).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use cookie::time::Duration as CookieDuration;
use orbiteus_auth::jwt::{AccessClaims, encode_access};
use orbiteus_auth::refresh_hash;
use orbiteus_core::new_id;
use rand::Rng;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;
use orbiteus_modules::table_name;
use orbiteus_rbac::Op;
use orbiteus_store::objects as obj;

use orbiteus_store::objects::ScopeSql;

#[derive(Deserialize)]
pub struct CreateShare {
    object: String,
    record_id: Uuid,
    permissions: Vec<String>,
    ttl_days: i64,
    label: Option<String>,
}

/// Create share link; token shown once.
pub async fn create_share(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<CreateShare>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let ttl = body.ttl_days.clamp(1, 30);
    let Some((module, object)) = body.object.split_once('.') else {
        return Err(ApiError::NotFound);
    };
    let Some((_, model)) = state.registry.object(module, object) else {
        return Err(ApiError::NotFound);
    };
    if !model.portal {
        return Err(ApiError::Forbidden);
    }
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !state
        .policies
        .can(&user.principal, &roles, &body.object, Op::Update)
    {
        return Err(ApiError::Forbidden);
    }
    let mut raw = [0u8; 24];
    rand::rng().fill_bytes(&mut raw);
    let token = format!("orb_shr_{}", hex(&raw));
    let id = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_share_links
          (id, tenant_id, object, record_id, permissions, token_hash, label, created_by, expires_at)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8, now() + make_interval(days => $9::int))
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(&body.object)
    .bind(body.record_id)
    .bind(&body.permissions)
    .bind(refresh_hash(&token))
    .bind(&body.label)
    .bind(user.principal.user_id)
    .bind(ttl as i32)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let url = format!("{}/s/{token}", state.cfg.public_url.trim_end_matches('/'));
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "url": url }))))
}

/// List shares for a record.
pub async fn list_shares(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, label, permissions, expires_at, revoked_at FROM kernel_share_links WHERE tenant_id = $1 AND object = $2 AND record_id = $3 ORDER BY created_at DESC",
    )
    .bind(user.principal.tenant_id)
    .bind(format!("{module}.{object}"))
    .bind(id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "label": r.get::<Option<String>, _>("label"),
                "permissions": r.get::<Vec<String>, _>("permissions"),
                "expires_at": r.get::<OffsetDateTime, _>("expires_at").to_string(),
                "revoked": r.get::<Option<OffsetDateTime>, _>("revoked_at").is_some(),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Revoke.
pub async fn revoke_share(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    sqlx::query(
        "UPDATE kernel_share_links SET revoked_at = now() WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Exchange {
    token: String,
}

/// Public exchange → cookie.
pub async fn exchange(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(body): Json<Exchange>,
) -> Result<(CookieJar, Json<Value>), ApiError> {
    let row = sqlx::query(
        "SELECT id, tenant_id, expires_at, revoked_at FROM kernel_share_links WHERE token_hash = $1",
    )
    .bind(refresh_hash(&body.token))
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::Unauthenticated)?;
    let revoked: Option<OffsetDateTime> = row.try_get("revoked_at").ok().flatten();
    let exp: OffsetDateTime = row
        .try_get("expires_at")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if revoked.is_some() || exp < OffsetDateTime::now_utc() {
        return Err(ApiError::Unauthenticated);
    }
    let sid: Uuid = row
        .try_get("id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let tid: Uuid = row
        .try_get("tenant_id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let jwt = encode_access(
        &state.cfg,
        &AccessClaims {
            iss: state.cfg.public_url.clone(),
            sub: sid,
            tid,
            sid: None,
            act: "portal".into(),
            iat: now,
            exp: now + 8 * 3600,
            jti: new_id(),
            cid: None,
        },
    )
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let cookie = Cookie::build(("orb_portal", jwt))
        .path("/api/v2/portal")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(state.cfg.cookie_secure)
        .max_age(CookieDuration::hours(8))
        .build();
    Ok((jar.add(cookie), Json(json!({ "ok": true }))))
}

async fn portal_link(
    state: &AppState,
    jar: &CookieJar,
) -> Result<(Uuid, Uuid, String, Vec<String>, Uuid), ApiError> {
    let Some(c) = jar.get("orb_portal") else {
        return Err(ApiError::Unauthenticated);
    };
    let claims = orbiteus_auth::decode_access(&state.cfg, c.value())
        .map_err(|_| ApiError::Unauthenticated)?;
    if claims.act != "portal" {
        return Err(ApiError::Unauthenticated);
    }
    let row = sqlx::query(
        "SELECT object, record_id, permissions, expires_at, revoked_at FROM kernel_share_links WHERE id = $1 AND tenant_id = $2",
    )
    .bind(claims.sub)
    .bind(claims.tid)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::Unauthenticated)?;
    let revoked: Option<OffsetDateTime> = row.try_get("revoked_at").ok().flatten();
    let exp: OffsetDateTime = row
        .try_get("expires_at")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if revoked.is_some() || exp < OffsetDateTime::now_utc() {
        return Err(ApiError::Unauthenticated);
    }
    let object: String = row
        .try_get("object")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let rec: Uuid = row
        .try_get("record_id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let perms: Vec<String> = row.try_get("permissions").unwrap_or_default();
    Ok((claims.tid, claims.sub, object, perms, rec))
}

/// Portal record (portal_visible fields).
pub async fn record(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Json<Value>, ApiError> {
    let (tid, _, object, perms, rec) = portal_link(&state, &jar).await?;
    if !perms.iter().any(|p| p == "read") {
        return Err(ApiError::Forbidden);
    }
    let Some((module, objn)) = object.split_once('.') else {
        return Err(ApiError::NotFound);
    };
    let Some((_, model)) = state.registry.object(module, objn) else {
        return Err(ApiError::NotFound);
    };
    let table = table_name(module, objn);
    let scope = ScopeSql {
        deny: false,
        branches: None,
    };
    let row = obj::get(&state.sqlx, &table, tid, rec, &scope)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound)?;
    let mut out = serde_json::Map::new();
    for f in &model.field {
        if f.portal_visible
            && let Some(v) = row.get(&f.name)
        {
            out.insert(f.name.clone(), v.clone());
        }
    }
    out.insert("id".into(), json!(rec));
    out.insert("object".into(), json!(object));
    Ok(Json(Value::Object(out)))
}

#[derive(Deserialize)]
pub struct CommentBody {
    body: String,
}

/// Portal comments.
pub async fn comments_get(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Json<Value>, ApiError> {
    let (tid, _, object, perms, rec) = portal_link(&state, &jar).await?;
    if !perms.iter().any(|p| p == "read" || p == "comment") {
        return Err(ApiError::Forbidden);
    }
    Ok(Json(
        json!({ "items": list_comments(&state, tid, &object, rec).await? }),
    ))
}

/// Post portal comment.
pub async fn comments_post(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(body): Json<CommentBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (tid, sid, object, perms, rec) = portal_link(&state, &jar).await?;
    if !perms.iter().any(|p| p == "comment") {
        return Err(ApiError::Forbidden);
    }
    let id = insert_comment(
        &state,
        tid,
        &object,
        rec,
        "portal",
        Some(sid),
        "Portal",
        &body.body,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

async fn list_comments(
    state: &AppState,
    tid: Uuid,
    object: &str,
    rec: Uuid,
) -> Result<Vec<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, author_kind, author_name, body, created_at FROM kernel_comments WHERE tenant_id = $1 AND object = $2 AND record_id = $3 ORDER BY created_at",
    )
    .bind(tid)
    .bind(object)
    .bind(rec)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "author_kind": r.get::<String, _>("author_kind"),
                "author_name": r.get::<String, _>("author_name"),
                "body": r.get::<String, _>("body"),
            })
        })
        .collect())
}

#[allow(clippy::too_many_arguments)]
async fn insert_comment(
    state: &AppState,
    tid: Uuid,
    object: &str,
    rec: Uuid,
    kind: &str,
    author_id: Option<Uuid>,
    name: &str,
    body: &str,
) -> Result<Uuid, ApiError> {
    if body.len() > 5000 || body.is_empty() {
        return Err(ApiError::Query("body must be 1..=5000".into()));
    }
    let id = new_id();
    sqlx::query(
        "INSERT INTO kernel_comments (id, tenant_id, object, record_id, author_kind, author_id, author_name, body) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(id)
    .bind(tid)
    .bind(object)
    .bind(rec)
    .bind(kind)
    .bind(author_id)
    .bind(name)
    .bind(body)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(id)
}

/// Internal comments list/post.
pub async fn object_comments_get(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(json!({
        "items": list_comments(&state, user.principal.tenant_id, &format!("{module}.{object}"), id).await?
    })))
}

/// Internal comment create.
pub async fn object_comments_post(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
    Json(body): Json<CommentBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let cid = insert_comment(
        &state,
        user.principal.tenant_id,
        &format!("{module}.{object}"),
        id,
        "user",
        Some(user.principal.user_id),
        "User",
        &body.body,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": cid }))))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
