//! Knowledge upload, search, reindex (T27).

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Multipart, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orbiteus_core::new_id;
use orbiteus_knowledge::{
    LocalFileStore, enqueue_ingest, resolve_mime, search as kn_search, stale_chunk_count,
};
use orbiteus_rbac::Op;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::objects::scope::to_sql;
use crate::state::AppState;

fn store(state: &AppState) -> LocalFileStore {
    LocalFileStore::new(state.cfg.files_path.clone(), state.cfg.files_max_bytes)
}

async fn roles(state: &AppState, user: &AuthUser) -> Result<Vec<String>, ApiError> {
    state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))
}

/// Copy collection visibility onto a document and enqueue ingest.
pub async fn after_document_write(
    tx: &mut orbiteus_store::PgTransaction<'_>,
    tenant_id: Uuid,
    document_id: Uuid,
    reingest: bool,
) -> Result<(), ApiError> {
    sqlx::query(
        r#"
        UPDATE m_knowledge_document d
        SET visibility = c.visibility,
            allowed_roles = c.allowed_roles,
            updated_at = now()
        FROM m_knowledge_collection c
        WHERE d.collection_id = c.id AND d.id = $1 AND d.tenant_id = $2 AND c.tenant_id = $2
        "#,
    )
    .bind(document_id)
    .bind(tenant_id)
    .execute(&mut **tx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let text: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "SELECT content_text FROM m_knowledge_document WHERE id = $1 AND tenant_id = $2",
    )
    .bind(document_id)
    .bind(tenant_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    if let Some(t) = text.filter(|s| !s.is_empty()) {
        sqlx::query(
            "UPDATE m_knowledge_document SET content_sha256 = $3 WHERE id = $1 AND tenant_id = $2",
        )
        .bind(document_id)
        .bind(tenant_id)
        .bind(sha256_hex(&t))
        .execute(&mut **tx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    if reingest {
        enqueue_ingest(tx, tenant_id, document_id)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    Ok(())
}

/// Collection visibility change copies to documents.
pub async fn after_collection_patch(
    tx: &mut orbiteus_store::PgTransaction<'_>,
    tenant_id: Uuid,
    collection_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query(
        r#"
        UPDATE m_knowledge_document d
        SET visibility = c.visibility,
            allowed_roles = c.allowed_roles,
            updated_at = now()
        FROM m_knowledge_collection c
        WHERE d.collection_id = c.id AND c.id = $1 AND d.tenant_id = $2 AND c.tenant_id = $2
        "#,
    )
    .bind(collection_id)
    .bind(tenant_id)
    .execute(&mut **tx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(())
}

/// Drop chunks on soft-delete.
pub async fn after_document_delete(
    tx: &mut orbiteus_store::PgTransaction<'_>,
    tenant_id: Uuid,
    document_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query(
        "DELETE FROM kernel_doc_chunks WHERE object = 'knowledge.document' AND record_id = $1 AND tenant_id = $2",
    )
    .bind(document_id)
    .bind(tenant_id)
    .execute(&mut **tx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(())
}

/// Multipart upload.
#[utoipa::path(post, path = "/api/v2/knowledge/documents/upload", operation_id = "post_api_v2_knowledge_documents_upload", tag = "knowledge", summary = "Upload document", responses((status = 200, description = "ok")))]
pub async fn upload(
    State(state): State<AppState>,
    user: AuthUser,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let roles = roles(&state, &user).await?;
    if !state
        .policies
        .can(&user.principal, &roles, "knowledge.document", Op::Create)
    {
        return Err(ApiError::Forbidden);
    }
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut filename = String::new();
    let mut ctype: Option<String> = None;
    let mut collection_id: Option<Uuid> = None;
    let mut title: Option<String> = None;
    let mut related_object: Option<String> = None;
    let mut related_id: Option<Uuid> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::BadBody(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                filename = field.file_name().unwrap_or("upload").to_string();
                ctype = field.content_type().map(str::to_string);
                file_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| ApiError::BadBody(e.to_string()))?
                        .to_vec(),
                );
            }
            "collection_id" => {
                let s = field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadBody(e.to_string()))?;
                collection_id = Some(
                    Uuid::parse_str(s.trim())
                        .map_err(|_| ApiError::BadBody("collection_id".into()))?,
                );
            }
            "title" => {
                title = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| ApiError::BadBody(e.to_string()))?,
                )
            }
            "related_object" => {
                related_object = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| ApiError::BadBody(e.to_string()))?,
                )
            }
            "related_id" => {
                let s = field
                    .text()
                    .await
                    .map_err(|e| ApiError::BadBody(e.to_string()))?;
                related_id = Uuid::parse_str(s.trim()).ok();
            }
            _ => {}
        }
    }
    let bytes = file_bytes.ok_or_else(|| ApiError::BadBody("file required".into()))?;
    if bytes.len() as u64 > state.cfg.files_max_bytes {
        return Err(ApiError::BadBody("file too large".into()));
    }
    let cid = collection_id.ok_or_else(|| ApiError::BadBody("collection_id required".into()))?;
    let mime =
        resolve_mime(ctype.as_deref(), &filename).map_err(|_| ApiError::UnsupportedFormat)?;
    let fs = store(&state);
    let file = fs
        .put(
            &state.sqlx,
            user.principal.tenant_id,
            user.principal.user_id,
            &filename,
            mime,
            &bytes,
        )
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let title = title
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(filename);
    let id = new_id();
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query(
        r#"
        INSERT INTO m_knowledge_document (
          id, tenant_id, created_by, updated_by, collection_id, title, source_type,
          file_id, mime_type, size_bytes, content_sha256, status
        ) VALUES ($1,$2,$3,$3,$4,$5,'upload',$6,$7,$8,$9,'pending')
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .bind(cid)
    .bind(&title)
    .bind(file.id)
    .bind(mime)
    .bind(file.size_bytes)
    .bind(&file.sha256)
    .execute(&mut *tx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    if let Some(obj) = related_object {
        sqlx::query(
            "UPDATE m_knowledge_document SET related_object = $2, related_id = $3 WHERE id = $1",
        )
        .bind(id)
        .bind(obj)
        .bind(related_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    after_document_write(&mut tx, user.principal.tenant_id, id, true).await?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "status": "pending", "title": title })),
    ))
}

#[derive(Deserialize)]
pub struct SearchBody {
    query: String,
    #[serde(default)]
    collection_id: Option<Uuid>,
    #[serde(default)]
    limit: Option<i64>,
}

/// POST search.
#[utoipa::path(post, path = "/api/v2/knowledge/search", operation_id = "post_api_v2_knowledge_search", tag = "knowledge", summary = "Search knowledge", responses((status = 200, description = "ok")))]
pub async fn search_http(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<SearchBody>,
) -> Result<Json<Value>, ApiError> {
    if body.query.is_empty() || body.query.len() > 1000 {
        return Err(ApiError::Query("query must be 1..=1000 characters".into()));
    }
    let roles = roles(&state, &user).await?;
    if !state
        .policies
        .can(&user.principal, &roles, "knowledge.document", Op::Read)
    {
        return Err(ApiError::Forbidden);
    }
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, "knowledge.document", Op::Read),
        &user.principal,
        &roles,
    );
    let out = kn_search(
        &state.sqlx,
        &state.http,
        &state.cfg,
        user.principal.tenant_id,
        &body.query,
        body.collection_id,
        body.limit.unwrap_or(8),
        scope,
        false,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    crate::metrics::inc_knowledge_searches();
    Ok(Json(serde_json::to_value(out).unwrap_or(json!({}))))
}

/// Download original file.
#[utoipa::path(get, path = "/api/v2/knowledge/documents/{id}/file", operation_id = "get_api_v2_knowledge_documents_id_file", tag = "knowledge", summary = "Download original file", responses((status = 200, description = "ok")))]
pub async fn download(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let roles = roles(&state, &user).await?;
    if !state
        .policies
        .can(&user.principal, &roles, "knowledge.document", Op::Read)
    {
        return Err(ApiError::NotFound);
    }
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, "knowledge.document", Op::Read),
        &user.principal,
        &roles,
    );
    let rec = orbiteus_store::objects::get(
        &state.sqlx,
        "m_knowledge_document",
        user.principal.tenant_id,
        id,
        &scope,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let file_id = rec
        .get("file_id")
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(ApiError::NotFound)?;
    let row = sqlx::query_as::<_, (String, String, String)>(
        "SELECT storage_path, original_name, mime_type FROM kernel_files WHERE id = $1 AND tenant_id = $2",
    )
    .bind(file_id)
    .bind(user.principal.tenant_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let bytes = store(&state)
        .read(&row.0)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&row.2)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    let disp = format!("attachment; filename=\"{}\"", row.1.replace('"', ""));
    if let Ok(v) = HeaderValue::from_str(&disp) {
        headers.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok((StatusCode::OK, headers, Bytes::from(bytes)).into_response())
}

/// Reindex.
#[utoipa::path(post, path = "/api/v2/knowledge/documents/{id}/reindex", operation_id = "post_api_v2_knowledge_documents_id_reindex", tag = "knowledge", summary = "Reindex document", responses((status = 200, description = "ok")))]
pub async fn reindex(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let roles = roles(&state, &user).await?;
    if !state
        .policies
        .can(&user.principal, &roles, "knowledge.document", Op::Update)
    {
        return Err(ApiError::NotFound);
    }
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let n = sqlx::query(
        "UPDATE m_knowledge_document SET status = 'pending', error = NULL, updated_at = now() WHERE id = $1 AND tenant_id = $2 AND active = true",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    enqueue_ingest(&mut tx, user.principal.tenant_id, id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(StatusCode::ACCEPTED)
}

/// SHA-256 hex of inline text (hooks).
pub fn sha256_hex(s: &str) -> String {
    let d = Sha256::digest(s.as_bytes());
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// Status tile.
pub async fn stale_chunks(state: &AppState) -> Option<serde_json::Value> {
    let n = stale_chunk_count(&state.sqlx, state.cfg.embeddings_model.as_deref())
        .await
        .ok()?;
    Some(json!({ "stale_chunks": n }))
}
