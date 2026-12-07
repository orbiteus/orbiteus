//! Outbox `knowledge.ingest` handler.

use orbiteus_core::{Config, new_id};
use orbiteus_store::{AuditEntry, Outcome};
use pgvector::Vector;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::chunk::{chunk, token_estimate};
use crate::embed::{configured, embed_texts};
use crate::error::KnowledgeError;
use crate::extract::extract;
use crate::files::LocalFileStore;

const MAX_CHUNKS: usize = 2000;

/// Result of one ingest job.
#[derive(Debug)]
pub enum IngestResult {
    /// Document ready.
    Ready,
    /// Outbox done; document failed.
    Permanent(&'static str),
    /// Retryable provider error.
    Retry(String),
}

/// Run ingest for `payload.document_id`.
pub async fn ingest(
    pool: &PgPool,
    http: &reqwest::Client,
    cfg: &Config,
    store: &LocalFileStore,
    tenant_id: Uuid,
    document_id: Uuid,
) -> IngestResult {
    match ingest_inner(pool, http, cfg, store, tenant_id, document_id).await {
        Ok(()) => IngestResult::Ready,
        Err(e) if e.retryable() => IngestResult::Retry(e.to_string()),
        Err(e) => {
            let code = e.code();
            let _ = fail_doc(pool, tenant_id, document_id, code).await;
            IngestResult::Permanent(code)
        }
    }
}

async fn ingest_inner(
    pool: &PgPool,
    http: &reqwest::Client,
    cfg: &Config,
    store: &LocalFileStore,
    tenant_id: Uuid,
    document_id: Uuid,
) -> Result<(), KnowledgeError> {
    let row = sqlx::query_as::<
        _,
        (
            bool,
            Option<String>,
            Option<Uuid>,
            Option<String>,
            Option<String>,
        ),
    >(
        r#"
        SELECT active, content_text, file_id, mime_type,
               (SELECT storage_path FROM kernel_files f WHERE f.id = d.file_id)
        FROM m_knowledge_document d
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(document_id)
    .bind(tenant_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    let Some((active, content_text, file_id, mime, storage_path)) = row else {
        return Ok(());
    };
    if !active {
        return Ok(());
    }
    sqlx::query(
        "UPDATE m_knowledge_document SET status = 'processing', updated_at = now() WHERE id = $1 AND tenant_id = $2",
    )
    .bind(document_id)
    .bind(tenant_id)
    .execute(pool)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;

    let text = if file_id.is_some() {
        let path = storage_path.ok_or_else(|| KnowledgeError::Internal("file path".into()))?;
        let mime = mime.as_deref().unwrap_or("text/plain");
        let bytes = store.read(&path).await?;
        extract(mime, &bytes)?
    } else {
        content_text.unwrap_or_default()
    };
    let text = crate::chunk::normalize(&text);
    if text.is_empty() {
        return Err(KnowledgeError::Empty);
    }
    let chunks = chunk(&text);
    if chunks.len() > MAX_CHUNKS {
        return Err(KnowledgeError::TooLarge);
    }
    let vectors = embed_texts(http, cfg, &chunks).await?;
    if let Some(vs) = &vectors
        && vs.iter().any(|v| v.len() != 1024)
    {
        return Err(KnowledgeError::EmbeddingDimension);
    }
    let model = cfg.embeddings_model.clone();
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    sqlx::query(
        "DELETE FROM kernel_doc_chunks WHERE object = 'knowledge.document' AND record_id = $1 AND tenant_id = $2",
    )
    .bind(document_id)
    .bind(tenant_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    for (i, content) in chunks.iter().enumerate() {
        let id = new_id();
        let est = token_estimate(content);
        let emb = vectors.as_ref().and_then(|v| v.get(i)).cloned();
        let vec = emb.map(Vector::from);
        sqlx::query(
            r#"
            INSERT INTO kernel_doc_chunks
              (id, tenant_id, object, record_id, ordinal, content, token_estimate, embedding, embedding_model)
            VALUES ($1,$2,'knowledge.document',$3,$4,$5,$6,$7,$8)
            "#,
        )
        .bind(id)
        .bind(tenant_id)
        .bind(document_id)
        .bind(i as i32)
        .bind(content)
        .bind(est)
        .bind(vec)
        .bind(if configured(cfg) { model.as_deref() } else { None })
        .execute(&mut *tx)
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    }
    sqlx::query(
        r#"
        UPDATE m_knowledge_document
        SET status = 'ready', chunk_count = $3, indexed_at = now(), error = NULL, updated_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(document_id)
    .bind(tenant_id)
    .bind(chunks.len() as i32)
    .execute(&mut *tx)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    let principal = orbiteus_core::Principal {
        user_id: Uuid::nil(),
        tenant_id,
        actor: orbiteus_core::Actor::System,
        auth: orbiteus_core::AuthMethod::Bearer,
        is_superadmin: true,
        request_id: document_id.to_string(),
    };
    orbiteus_store::record(
        &mut tx,
        AuditEntry {
            principal: &principal,
            object: Some("knowledge.document"),
            record_id: Some(document_id),
            operation: "knowledge.indexed",
            action_id: None,
            outcome: Outcome::Ok,
            diff: None,
            metadata: json!({
                "chunk_count": chunks.len(),
                "mode": if configured(cfg) { "vector" } else { "full_text" }
            }),
        },
    )
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    Ok(())
}

/// Mark failed after last retry.
pub async fn fail_doc(
    pool: &PgPool,
    tenant_id: Uuid,
    document_id: Uuid,
    code: &str,
) -> Result<(), KnowledgeError> {
    sqlx::query(
        r#"
        UPDATE m_knowledge_document
        SET status = 'failed', error = $3, updated_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(document_id)
    .bind(tenant_id)
    .bind(code)
    .execute(pool)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    Ok(())
}

/// Enqueue ingest in an open transaction.
pub async fn enqueue_ingest(
    tx: &mut orbiteus_store::PgTransaction<'_>,
    tenant_id: Uuid,
    document_id: Uuid,
) -> Result<(), KnowledgeError> {
    sqlx::query(
        "UPDATE m_knowledge_document SET status = 'pending', error = NULL, updated_at = now() WHERE id = $1 AND tenant_id = $2",
    )
    .bind(document_id)
    .bind(tenant_id)
    .execute(&mut **tx)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    orbiteus_store::outbox::enqueue(
        tx,
        tenant_id,
        "knowledge.ingest",
        json!({ "document_id": document_id }),
        None,
    )
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    Ok(())
}

/// Embed `embed_fields` of one record into `kernel_doc_chunks`.
#[allow(clippy::too_many_arguments)]
pub async fn embed_record(
    pool: &PgPool,
    http: &reqwest::Client,
    cfg: &Config,
    tenant_id: Uuid,
    object: &str,
    record_id: Uuid,
    fields: &[String],
    table: &str,
) -> Result<(), KnowledgeError> {
    if !orbiteus_store::objects::ident_ok(table) {
        return Err(KnowledgeError::Internal("table".into()));
    }
    let rec = orbiteus_store::objects::get(
        pool,
        table,
        tenant_id,
        record_id,
        &orbiteus_store::objects::ScopeSql::default(),
    )
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    let Some(rec) = rec else {
        sqlx::query(
            "DELETE FROM kernel_doc_chunks WHERE tenant_id = $1 AND object = $2 AND record_id = $3",
        )
        .bind(tenant_id)
        .bind(object)
        .bind(record_id)
        .execute(pool)
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
        return Ok(());
    };
    let mut text = String::new();
    for f in fields {
        if let Some(v) = rec.get(f) {
            match v {
                serde_json::Value::String(s) => {
                    if !s.is_empty() {
                        text.push_str(s);
                        text.push('\n');
                    }
                }
                serde_json::Value::Null => {}
                other => {
                    text.push_str(&other.to_string());
                    text.push('\n');
                }
            }
        }
    }
    let text = crate::chunk::normalize(&text);
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    sqlx::query(
        "DELETE FROM kernel_doc_chunks WHERE tenant_id = $1 AND object = $2 AND record_id = $3",
    )
    .bind(tenant_id)
    .bind(object)
    .bind(record_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    if text.is_empty() {
        tx.commit()
            .await
            .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
        return Ok(());
    }
    let chunks = chunk(&text);
    if chunks.len() > MAX_CHUNKS {
        return Err(KnowledgeError::TooLarge);
    }
    let vectors = embed_texts(http, cfg, &chunks).await?;
    if let Some(vs) = &vectors
        && vs.iter().any(|v| v.len() != 1024)
    {
        return Err(KnowledgeError::EmbeddingDimension);
    }
    let model = cfg.embeddings_model.clone();
    for (i, content) in chunks.iter().enumerate() {
        let emb = vectors.as_ref().and_then(|v| v.get(i)).cloned();
        let vec = emb.map(Vector::from);
        sqlx::query(
            r#"
            INSERT INTO kernel_doc_chunks
              (id, tenant_id, object, record_id, ordinal, content, token_estimate, embedding, embedding_model)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
            "#,
        )
        .bind(new_id())
        .bind(tenant_id)
        .bind(object)
        .bind(record_id)
        .bind(i as i32)
        .bind(content)
        .bind(token_estimate(content))
        .bind(vec)
        .bind(if configured(cfg) { model.as_deref() } else { None })
        .execute(&mut *tx)
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    }
    tx.commit()
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    Ok(())
}
