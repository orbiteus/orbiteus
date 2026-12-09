//! Share links and portal (F11).

use axum::Json;
use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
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
use orbiteus_knowledge::LocalFileStore;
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
#[utoipa::path(post, path = "/api/v2/share-links", operation_id = "post_api_v2_share_links", tag = "portal", summary = "Create share link", responses((status = 200, description = "ok")))]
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
#[utoipa::path(get, path = "/api/v2/objects/{module}/{object}/{id}/share-links", operation_id = "get_api_v2_objects_module_object_id_share_links", tag = "portal", summary = "List share links", responses((status = 200, description = "ok")))]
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
#[utoipa::path(delete, path = "/api/v2/share-links/{id}", operation_id = "delete_api_v2_share_links_id", tag = "portal", summary = "Revoke share link", responses((status = 200, description = "ok")))]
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
#[utoipa::path(post, path = "/api/v2/portal/exchange", operation_id = "post_api_v2_portal_exchange", tag = "portal", summary = "Exchange share token", responses((status = 200, description = "ok")))]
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
#[utoipa::path(get, path = "/api/v2/portal/record", operation_id = "get_api_v2_portal_record", tag = "portal", summary = "Portal record", responses((status = 200, description = "ok")))]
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
#[utoipa::path(get, path = "/api/v2/portal/comments", operation_id = "get_api_v2_portal_comments", tag = "portal", summary = "Portal comments", responses((status = 200, description = "ok")))]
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
#[utoipa::path(post, path = "/api/v2/portal/comments", operation_id = "post_api_v2_portal_comments", tag = "portal", summary = "Post portal comment", responses((status = 200, description = "ok")))]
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
                "created_at": r.get::<OffsetDateTime, _>("created_at").to_string(),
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
#[utoipa::path(get, path = "/api/v2/objects/{module}/{object}/{id}/comments", operation_id = "get_api_v2_objects_module_object_id_comments", tag = "objects", summary = "Object comments", responses((status = 200, description = "ok")))]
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
#[utoipa::path(post, path = "/api/v2/objects/{module}/{object}/{id}/comments", operation_id = "post_api_v2_objects_module_object_id_comments", tag = "objects", summary = "Post object comment", responses((status = 200, description = "ok")))]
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

/// Portal attachments on the shared record.
#[utoipa::path(get, path = "/api/v2/portal/attachments", operation_id = "get_api_v2_portal_attachments", tag = "portal", summary = "Portal attachments", responses((status = 200, description = "ok")))]
pub async fn attachments_get(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<Json<Value>, ApiError> {
    let (tid, _, object, perms, rec) = portal_link(&state, &jar).await?;
    if !perms.iter().any(|p| p == "read" || p == "upload") {
        return Err(ApiError::Forbidden);
    }
    let rows = sqlx::query(
        "SELECT id, name, mime_type, size_bytes, created_at FROM kernel_attachments WHERE tenant_id = $1 AND object = $2 AND record_id = $3 AND active ORDER BY created_at",
    )
    .bind(tid)
    .bind(&object)
    .bind(rec)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "name": r.get::<String, _>("name"),
                "mime_type": r.get::<String, _>("mime_type"),
                "size_bytes": r.get::<i64, _>("size_bytes"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Upload attachment as portal actor (`upload` permission).
#[utoipa::path(post, path = "/api/v2/portal/attachments", operation_id = "post_api_v2_portal_attachments", tag = "portal", summary = "Portal upload", responses((status = 200, description = "ok")))]
pub async fn attachments_post(
    State(state): State<AppState>,
    jar: CookieJar,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (tid, sid, object, perms, rec) = portal_link(&state, &jar).await?;
    if !perms.iter().any(|p| p == "upload") {
        return Err(ApiError::Forbidden);
    }
    let mut bytes = None;
    let mut filename = "file".to_string();
    let mut mime = "application/octet-stream".to_string();
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() == Some("file") {
            filename = field.file_name().unwrap_or("file").to_string();
            if let Some(ct) = field.content_type() {
                mime = ct.to_string();
            }
            bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| ApiError::BadBody(e.to_string()))?,
            );
        }
    }
    let bytes = bytes.ok_or_else(|| ApiError::BadBody("file is required".into()))?;
    let store = LocalFileStore::new(state.cfg.files_path.clone(), state.cfg.files_max_bytes);
    let file = store
        .put(&state.sqlx, tid, sid, &filename, &mime, &bytes)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let aid = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_attachments
          (id, tenant_id, object, record_id, file_id, name, mime_type, size_bytes, source, created_by)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'portal',$9)
        "#,
    )
    .bind(aid)
    .bind(tid)
    .bind(&object)
    .bind(rec)
    .bind(file.id)
    .bind(&filename)
    .bind(&mime)
    .bind(file.size_bytes)
    .bind(sid)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": aid, "name": filename, "size_bytes": file.size_bytes })),
    ))
}

/// Download an attachment that belongs to the shared record.
#[utoipa::path(get, path = "/api/v2/portal/attachments/{id}/download", operation_id = "get_api_v2_portal_attachments_id_download", tag = "portal", summary = "Portal download", responses((status = 200, description = "ok")))]
pub async fn attachments_download(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let (tid, _, object, perms, rec) = portal_link(&state, &jar).await?;
    if !perms.iter().any(|p| p == "read" || p == "upload") {
        return Err(ApiError::Forbidden);
    }
    let row = sqlx::query(
        r#"
        SELECT a.name, a.mime_type, f.storage_path
        FROM kernel_attachments a
        JOIN kernel_files f ON f.id = a.file_id
        WHERE a.id = $1 AND a.tenant_id = $2 AND a.object = $3 AND a.record_id = $4 AND a.active
        "#,
    )
    .bind(id)
    .bind(tid)
    .bind(&object)
    .bind(rec)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let path: String = row
        .try_get("storage_path")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let name: String = row
        .try_get("name")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mime: String = row
        .try_get("mime_type")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let bytes = tokio::fs::read(state.cfg.files_path.join(&path))
        .await
        .map_err(|_| ApiError::NotFound)?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{name}\""))
            .unwrap_or(HeaderValue::from_static("attachment")),
    );
    headers.insert(
        header::HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    Ok((StatusCode::OK, headers, bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
