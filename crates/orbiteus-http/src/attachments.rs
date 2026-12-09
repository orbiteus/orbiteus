//! Record attachments (F8).

use axum::Json;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use orbiteus_core::new_id;
use orbiteus_knowledge::LocalFileStore;
use orbiteus_rbac::Op;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::objects::scope::to_sql;
use crate::state::AppState;
use orbiteus_modules::table_name;
use orbiteus_store::objects as obj;
use orbiteus_store::{AuditEntry, Outcome};

fn store(state: &AppState) -> LocalFileStore {
    LocalFileStore::new(state.cfg.files_path.clone(), state.cfg.files_max_bytes)
}

async fn record_visible(
    state: &AppState,
    user: &AuthUser,
    module: &str,
    object: &str,
    id: Uuid,
    op: Op,
) -> Result<(), ApiError> {
    crate::objects::tenant::require(state, user.principal.tenant_id, module).await?;
    let key = format!("{module}.{object}");
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !state.policies.can(&user.principal, &roles, &key, op) {
        return Err(ApiError::NotFound);
    }
    let table = table_name(module, object);
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Read),
        &user.principal,
        &roles,
    );
    obj::get(&state.sqlx, &table, user.principal.tenant_id, id, &scope)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or(ApiError::NotFound)?;
    Ok(())
}

/// GET attachments on a record.
#[utoipa::path(get, path = "/api/v2/objects/{module}/{object}/{id}/attachments", operation_id = "get_api_v2_objects_module_object_id_attachments", tag = "objects", summary = "List record attachments", responses((status = 200, description = "ok")))]
pub async fn list_for_record(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
) -> Result<Json<Value>, ApiError> {
    record_visible(&state, &user, &module, &object, id, Op::Read).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, name, mime_type, size_bytes, source, created_at
        FROM kernel_attachments
        WHERE tenant_id = $1 AND object = $2 AND record_id = $3 AND active
        ORDER BY created_at
        "#,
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
                "name": r.get::<String, _>("name"),
                "mime_type": r.get::<String, _>("mime_type"),
                "size_bytes": r.get::<i64, _>("size_bytes"),
                "source": r.get::<String, _>("source"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// POST multipart file.
#[utoipa::path(post, path = "/api/v2/objects/{module}/{object}/{id}/attachments", operation_id = "post_api_v2_objects_module_object_id_attachments", tag = "objects", summary = "Upload record attachment", responses((status = 200, description = "ok")))]
pub async fn upload_for_record(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    record_visible(&state, &user, &module, &object, id, Op::Update).await?;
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
    let file = store(&state)
        .put(
            &state.sqlx,
            user.principal.tenant_id,
            user.principal.user_id,
            &filename,
            &mime,
            &bytes,
        )
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let aid = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_attachments
          (id, tenant_id, object, record_id, file_id, name, mime_type, size_bytes, source, created_by)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,'user',$9)
        "#,
    )
    .bind(aid)
    .bind(user.principal.tenant_id)
    .bind(format!("{module}.{object}"))
    .bind(id)
    .bind(file.id)
    .bind(&filename)
    .bind(&mime)
    .bind(file.size_bytes)
    .bind(user.principal.user_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.attachment",
            Some(aid),
            "create",
        )
        .await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": aid, "name": filename, "size_bytes": file.size_bytes })),
    ))
}

/// GET download.
#[utoipa::path(get, path = "/api/v2/attachments/{id}/download", operation_id = "get_api_v2_attachments_id_download", tag = "objects", summary = "Download attachment", responses((status = 200, description = "ok")))]
pub async fn download(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT a.object, a.record_id, a.name, a.mime_type, f.storage_path
        FROM kernel_attachments a
        JOIN kernel_files f ON f.id = a.file_id
        WHERE a.id = $1 AND a.tenant_id = $2 AND a.active
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let object: String = row
        .try_get("object")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let rec: Uuid = row
        .try_get("record_id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let (module, objn) = object.split_once('.').ok_or(ApiError::NotFound)?;
    record_visible(&state, &user, module, objn, rec, Op::Read).await?;
    let path: String = row
        .try_get("storage_path")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let name: String = row
        .try_get("name")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mime: String = row
        .try_get("mime_type")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let abs = state.cfg.files_path.join(&path);
    let bytes = tokio::fs::read(&abs)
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

/// Soft delete.
#[utoipa::path(delete, path = "/api/v2/attachments/{id}", operation_id = "delete_api_v2_attachments_id", tag = "objects", summary = "Delete attachment", responses((status = 200, description = "ok")))]
pub async fn delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let row = sqlx::query(
        "SELECT object, record_id FROM kernel_attachments WHERE id = $1 AND tenant_id = $2 AND active",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let object: String = row
        .try_get("object")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let rec: Uuid = row
        .try_get("record_id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let (module, objn) = object.split_once('.').ok_or(ApiError::NotFound)?;
    record_visible(&state, &user, module, objn, rec, Op::Update).await?;
    sqlx::query("UPDATE kernel_attachments SET active = false WHERE id = $1")
        .bind(id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    orbiteus_store::record(
        &mut tx,
        AuditEntry {
            principal: &user.principal,
            object: Some(&object),
            record_id: Some(rec),
            operation: "attachment.removed",
            action_id: None,
            outcome: Outcome::Ok,
            diff: None,
            metadata: json!({ "attachment_id": id }),
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.attachment",
            Some(id),
            "delete",
        )
        .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ToKnowledge {
    collection_id: Uuid,
}

/// Convert attachment into a knowledge document (same file_id).
#[utoipa::path(post, path = "/api/v2/attachments/{id}/to-knowledge", operation_id = "post_api_v2_attachments_id_to_knowledge", tag = "objects", summary = "Attachment to knowledge", responses((status = 200, description = "ok")))]
pub async fn to_knowledge(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<ToKnowledge>,
) -> Result<Json<Value>, ApiError> {
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !state
        .policies
        .can(&user.principal, &roles, "knowledge.document", Op::Create)
    {
        return Err(ApiError::Forbidden);
    }
    let row = sqlx::query(
        "SELECT file_id, name, mime_type, size_bytes FROM kernel_attachments WHERE id = $1 AND tenant_id = $2 AND active",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let file_id: Uuid = row
        .try_get("file_id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let name: String = row
        .try_get("name")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mime: String = row
        .try_get("mime_type")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let size: i64 = row
        .try_get("size_bytes")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let did = new_id();
    sqlx::query(
        r#"
        INSERT INTO m_knowledge_document (
          id, tenant_id, created_by, updated_by, collection_id, title, source_type,
          file_id, mime_type, size_bytes, status
        ) VALUES ($1,$2,$3,$3,$4,$5,'attachment',$6,$7,$8,'pending')
        "#,
    )
    .bind(did)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .bind(body.collection_id)
    .bind(&name)
    .bind(file_id)
    .bind(&mime)
    .bind(size)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(json!({ "document_id": did })))
}

#[derive(Deserialize)]
pub struct AdminFilter {
    object: Option<String>,
}

/// Admin list.
#[utoipa::path(get, path = "/api/v2/admin/attachments", operation_id = "get_api_v2_admin_attachments", tag = "admin", summary = "List attachments", responses((status = 200, description = "ok")))]
pub async fn admin_list(
    State(state): State<AppState>,
    crate::admin::AdminUser(user): crate::admin::AdminUser,
    Query(q): Query<AdminFilter>,
) -> Result<Json<Value>, ApiError> {
    let rows = if let Some(obj) = q.object {
        sqlx::query(
            "SELECT id, object, record_id, name, mime_type, size_bytes, created_at FROM kernel_attachments WHERE tenant_id = $1 AND active AND object = $2 ORDER BY created_at DESC LIMIT 100",
        )
        .bind(user.principal.tenant_id)
        .bind(obj)
        .fetch_all(&state.sqlx)
        .await
    } else {
        sqlx::query(
            "SELECT id, object, record_id, name, mime_type, size_bytes, created_at FROM kernel_attachments WHERE tenant_id = $1 AND active ORDER BY created_at DESC LIMIT 100",
        )
        .bind(user.principal.tenant_id)
        .fetch_all(&state.sqlx)
        .await
    }
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "object": r.get::<String, _>("object"),
                "record_id": r.get::<Uuid, _>("record_id"),
                "name": r.get::<String, _>("name"),
                "mime_type": r.get::<String, _>("mime_type"),
                "size_bytes": r.get::<i64, _>("size_bytes"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}
