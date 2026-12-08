//! `orbiteusd knowledge reindex`.

use anyhow::{Context, Result};
use orbiteus_core::Config;
use orbiteus_knowledge::enqueue_ingest;
use sqlx::Row;
use uuid::Uuid;

/// Enqueue ingest for documents (`--all` or `--stale`).
pub async fn reindex(cfg: &Config, tenant: Option<&str>, all: bool, stale: bool) -> Result<()> {
    let pool = orbiteus_store::connect_sqlx(&cfg.database_url, 5).await?;
    let tenant_id: Option<Uuid> = if let Some(slug) = tenant {
        sqlx::query_scalar("SELECT id FROM kernel_tenants WHERE slug = $1")
            .bind(slug)
            .fetch_optional(&pool)
            .await?
            .context("tenant not found")?
    } else {
        None
    };
    let rows = if stale {
        let model = cfg.embeddings_model.clone().unwrap_or_default();
        sqlx::query(
            r#"
            SELECT DISTINCT d.id, d.tenant_id
            FROM m_knowledge_document d
            JOIN kernel_doc_chunks c ON c.record_id = d.id AND c.object = 'knowledge.document'
            WHERE d.active AND ($1::uuid IS NULL OR d.tenant_id = $1)
              AND c.embedding_model IS DISTINCT FROM $2
            "#,
        )
        .bind(tenant_id)
        .bind(&model)
        .fetch_all(&pool)
        .await?
    } else if all {
        sqlx::query(
            r#"
            SELECT id, tenant_id FROM m_knowledge_document
            WHERE active AND ($1::uuid IS NULL OR tenant_id = $1)
            "#,
        )
        .bind(tenant_id)
        .fetch_all(&pool)
        .await?
    } else {
        anyhow::bail!("pass --all or --stale");
    };
    let mut n = 0u64;
    for row in rows {
        let id: Uuid = row.try_get("id")?;
        let tid: Uuid = row.try_get("tenant_id")?;
        let mut tx = pool.begin().await?;
        enqueue_ingest(&mut tx, tid, id)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        tx.commit().await?;
        n += 1;
    }
    tracing::info!(n, "knowledge reindex enqueued");
    println!("enqueued {n} documents");
    Ok(())
}
