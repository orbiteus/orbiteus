//! Full-text and vector search.

use orbiteus_core::Config;
use orbiteus_store::objects::{
    Cell, Clause, Cmp, CountMode, ListQuery, ScopeSql, SortSpec, list as list_objects,
};
use pgvector::Vector;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::embed::{configured, embed_texts};
use crate::error::KnowledgeError;

/// One hit.
#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub chunk_id: Uuid,
    pub document_id: Uuid,
    pub document_title: String,
    pub collection_id: Uuid,
    pub ordinal: i32,
    pub score: f64,
    pub content: String,
}

/// Search response.
#[derive(Debug, Serialize)]
pub struct SearchOut {
    pub mode: &'static str,
    pub results: Vec<SearchHit>,
}

/// Search documents the scope can read.
#[allow(clippy::too_many_arguments)]
pub async fn search(
    pool: &PgPool,
    http: &reqwest::Client,
    cfg: &Config,
    tenant_id: Uuid,
    query: &str,
    collection_id: Option<Uuid>,
    limit: i64,
    scope: ScopeSql,
    mcp: bool,
) -> Result<SearchOut, KnowledgeError> {
    let limit = limit.clamp(1, if mcp { 10 } else { 25 });
    let ids = visible_docs(pool, tenant_id, collection_id, scope).await?;
    if ids.is_empty() {
        return Ok(SearchOut {
            mode: if configured(cfg) {
                "vector"
            } else {
                "full_text"
            },
            results: Vec::new(),
        });
    }
    if configured(cfg) {
        let vecs = embed_texts(http, cfg, &[query.to_string()])
            .await?
            .ok_or_else(|| KnowledgeError::Internal("embed".into()))?;
        let Some(q) = vecs.into_iter().next() else {
            return Err(KnowledgeError::Internal("embed empty".into()));
        };
        if q.len() != 1024 {
            return Err(KnowledgeError::EmbeddingDimension);
        }
        let model = cfg.embeddings_model.clone().unwrap_or_default();
        let hits = vector_sql(pool, tenant_id, Vector::from(q), &model, &ids, limit).await?;
        Ok(SearchOut {
            mode: "vector",
            results: hits,
        })
    } else {
        let hits = fts_sql(pool, tenant_id, query, &ids, limit).await?;
        Ok(SearchOut {
            mode: "full_text",
            results: hits,
        })
    }
}

async fn visible_docs(
    pool: &PgPool,
    tenant_id: Uuid,
    collection_id: Option<Uuid>,
    scope: ScopeSql,
) -> Result<Vec<Uuid>, KnowledgeError> {
    let mut filters = Vec::new();
    if let Some(cid) = collection_id {
        filters.push(Clause {
            column: "collection_id".into(),
            op: Cmp::Eq,
            value: Cell::Uuid(cid),
        });
    }
    filters.push(Clause {
        column: "status".into(),
        op: Cmp::Eq,
        value: Cell::Text("ready".into()),
    });
    let listed = list_objects(
        pool,
        ListQuery {
            table: "m_knowledge_document",
            tenant_id,
            active: Some(true),
            filters,
            q: None,
            scope,
            sort: vec![SortSpec {
                column: "created_at".into(),
                desc: true,
            }],
            limit: 10_000,
            offset: 0,
            count: CountMode::None,
        },
    )
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    let mut ids = Vec::new();
    for item in listed.items {
        if let Some(id) = item
            .get("id")
            .and_then(|v| v.as_str())
            .and_then(|s| Uuid::parse_str(s).ok())
        {
            ids.push(id);
        }
    }
    Ok(ids)
}

async fn fts_sql(
    pool: &PgPool,
    tenant_id: Uuid,
    query: &str,
    ids: &[Uuid],
    limit: i64,
) -> Result<Vec<SearchHit>, KnowledgeError> {
    let rows = sqlx::query_as::<_, (Uuid, Uuid, i32, String, String, Uuid, f64)>(
        r#"
        SELECT c.id, c.record_id, c.ordinal, c.content, d.title, d.collection_id,
               ts_rank(c.content_tsv, plainto_tsquery('simple', $3))::float8 AS score
        FROM kernel_doc_chunks c
        JOIN m_knowledge_document d ON d.id = c.record_id AND c.object = 'knowledge.document'
        WHERE c.tenant_id = $1 AND d.tenant_id = $1
          AND c.record_id = ANY($2)
          AND c.content_tsv @@ plainto_tsquery('simple', $3)
        ORDER BY score DESC
        LIMIT $4
        "#,
    )
    .bind(tenant_id)
    .bind(ids)
    .bind(query)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    Ok(map_rows(rows))
}

async fn vector_sql(
    pool: &PgPool,
    tenant_id: Uuid,
    q: Vector,
    model: &str,
    ids: &[Uuid],
    limit: i64,
) -> Result<Vec<SearchHit>, KnowledgeError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    let _ = sqlx::query("SET LOCAL hnsw.iterative_scan = relaxed_order")
        .execute(&mut *tx)
        .await;
    let rows = sqlx::query_as::<_, (Uuid, Uuid, i32, String, String, Uuid, f64)>(
        r#"
        SELECT c.id, c.record_id, c.ordinal, c.content, d.title, d.collection_id,
               (1 - (c.embedding <=> $3))::float8 AS score
        FROM kernel_doc_chunks c
        JOIN m_knowledge_document d ON d.id = c.record_id AND c.object = 'knowledge.document'
        WHERE c.tenant_id = $1 AND d.tenant_id = $1
          AND c.record_id = ANY($2)
          AND c.embedding IS NOT NULL
          AND c.embedding_model = $5
        ORDER BY c.embedding <=> $3
        LIMIT $4
        "#,
    )
    .bind(tenant_id)
    .bind(ids)
    .bind(q)
    .bind(limit)
    .bind(model)
    .fetch_all(&mut *tx)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    Ok(map_rows(rows))
}

fn map_rows(rows: Vec<(Uuid, Uuid, i32, String, String, Uuid, f64)>) -> Vec<SearchHit> {
    rows.into_iter()
        .map(|r| SearchHit {
            chunk_id: r.0,
            document_id: r.1,
            ordinal: r.2,
            content: r.3,
            document_title: r.4,
            collection_id: r.5,
            score: r.6,
        })
        .collect()
}

/// Semantic search over `embed_fields` chunks for one object.
pub async fn search_records(
    pool: &PgPool,
    http: &reqwest::Client,
    cfg: &Config,
    tenant_id: Uuid,
    object: &str,
    query: &str,
    limit: i64,
) -> Result<SearchOut, KnowledgeError> {
    let limit = limit.clamp(1, 10);
    if configured(cfg) {
        let vecs = embed_texts(http, cfg, &[query.to_string()])
            .await?
            .ok_or_else(|| KnowledgeError::Internal("embed".into()))?;
        let Some(q) = vecs.into_iter().next() else {
            return Err(KnowledgeError::Internal("embed empty".into()));
        };
        if q.len() != 1024 {
            return Err(KnowledgeError::EmbeddingDimension);
        }
        let model = cfg.embeddings_model.clone().unwrap_or_default();
        let rows = sqlx::query_as::<_, (Uuid, Uuid, i32, String, f64)>(
            r#"
            SELECT c.id, c.record_id, c.ordinal, c.content,
                   (1 - (c.embedding <=> $3))::float8 AS score
            FROM kernel_doc_chunks c
            WHERE c.tenant_id = $1 AND c.object = $2
              AND c.embedding IS NOT NULL
              AND c.embedding_model = $4
            ORDER BY c.embedding <=> $3
            LIMIT $5
            "#,
        )
        .bind(tenant_id)
        .bind(object)
        .bind(Vector::from(q))
        .bind(&model)
        .bind(limit)
        .fetch_all(pool)
        .await
        .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
        return Ok(SearchOut {
            mode: "vector",
            results: rows
                .into_iter()
                .map(|r| SearchHit {
                    chunk_id: r.0,
                    document_id: r.1,
                    ordinal: r.2,
                    content: r.3.clone(),
                    document_title: r.3.chars().take(80).collect(),
                    collection_id: Uuid::nil(),
                    score: r.4,
                })
                .collect(),
        });
    }
    let rows = sqlx::query_as::<_, (Uuid, Uuid, i32, String, f64)>(
        r#"
        SELECT c.id, c.record_id, c.ordinal, c.content,
               ts_rank(c.content_tsv, plainto_tsquery('simple', $3))::float8 AS score
        FROM kernel_doc_chunks c
        WHERE c.tenant_id = $1 AND c.object = $2
          AND c.content_tsv @@ plainto_tsquery('simple', $3)
        ORDER BY score DESC
        LIMIT $4
        "#,
    )
    .bind(tenant_id)
    .bind(object)
    .bind(query)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|e| KnowledgeError::Internal(e.to_string()))?;
    Ok(SearchOut {
        mode: "full_text",
        results: rows
            .into_iter()
            .map(|r| SearchHit {
                chunk_id: r.0,
                document_id: r.1,
                ordinal: r.2,
                content: r.3.clone(),
                document_title: r.3.chars().take(80).collect(),
                collection_id: Uuid::nil(),
                score: r.4,
            })
            .collect(),
    })
}

/// Chunks whose model ≠ current.
pub async fn stale_chunk_count(pool: &PgPool, model: Option<&str>) -> Result<i64, KnowledgeError> {
    let n = if let Some(m) = model {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM kernel_doc_chunks WHERE embedding IS NOT NULL AND embedding_model IS DISTINCT FROM $1",
        )
        .bind(m)
        .fetch_one(pool)
        .await
    } else {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM kernel_doc_chunks WHERE embedding IS NOT NULL",
        )
        .fetch_one(pool)
        .await
    };
    n.map_err(|e| KnowledgeError::Internal(e.to_string()))
}
