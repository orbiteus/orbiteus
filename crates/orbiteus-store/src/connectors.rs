//! `kernel_connector_instances` and sync cursors.

use serde_json::Value;
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{PgTransaction, StoreError};

/// One connector instance row.
#[derive(Debug, Clone)]
pub struct ConnectorInstance {
    /// Id.
    pub id: Uuid,
    /// Tenant.
    pub tenant_id: Uuid,
    /// Type id (`http_json`).
    pub connector_type: String,
    /// Unique per tenant.
    pub name: String,
    /// Non-secret config.
    pub config: Value,
    /// AES-GCM blob.
    pub secret_enc: Option<Vec<u8>>,
    /// Scheduled sync.
    pub enabled: bool,
    /// Seconds; `None` = no schedule.
    pub sync_interval_secs: Option<i32>,
    /// Last successful/finished sync.
    pub last_sync_at: Option<OffsetDateTime>,
    /// Last error text.
    pub last_error: Option<String>,
    /// Created.
    pub created_at: OffsetDateTime,
}

fn map_row(row: sqlx::postgres::PgRow) -> Result<ConnectorInstance, StoreError> {
    Ok(ConnectorInstance {
        id: row.try_get("id")?,
        tenant_id: row.try_get("tenant_id")?,
        connector_type: row.try_get("connector_type")?,
        name: row.try_get("name")?,
        config: row.try_get("config")?,
        secret_enc: row.try_get("secret_enc")?,
        enabled: row.try_get("enabled")?,
        sync_interval_secs: row.try_get("sync_interval_secs")?,
        last_sync_at: row.try_get("last_sync_at")?,
        last_error: row.try_get("last_error")?,
        created_at: row.try_get("created_at")?,
    })
}

/// List instances in a tenant.
pub async fn list(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
) -> Result<Vec<ConnectorInstance>, StoreError> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, connector_type, name, config, secret_enc, enabled,
                sync_interval_secs, last_sync_at, last_error, created_at
         FROM kernel_connector_instances WHERE tenant_id = $1 ORDER BY name",
    )
    .bind(tenant_id)
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(map_row).collect()
}

/// Get one instance in a tenant.
pub async fn get(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
    id: Uuid,
) -> Result<Option<ConnectorInstance>, StoreError> {
    let row = sqlx::query(
        "SELECT id, tenant_id, connector_type, name, config, secret_enc, enabled,
                sync_interval_secs, last_sync_at, last_error, created_at
         FROM kernel_connector_instances WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(pool)
    .await?;
    row.map(map_row).transpose()
}

/// Enabled instances of a type in a tenant.
pub async fn enabled_of_type(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
    connector_type: &str,
) -> Result<Vec<ConnectorInstance>, StoreError> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, connector_type, name, config, secret_enc, enabled,
                sync_interval_secs, last_sync_at, last_error, created_at
         FROM kernel_connector_instances
         WHERE tenant_id = $1 AND connector_type = $2 AND enabled = true
         ORDER BY name",
    )
    .bind(tenant_id)
    .bind(connector_type)
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(map_row).collect()
}

/// Insert.
pub async fn insert(pool: &sqlx::PgPool, row: &ConnectorInstance) -> Result<(), StoreError> {
    sqlx::query(
        r#"
        INSERT INTO kernel_connector_instances (
            id, tenant_id, connector_type, name, config, secret_enc, enabled, sync_interval_secs
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
        "#,
    )
    .bind(row.id)
    .bind(row.tenant_id)
    .bind(&row.connector_type)
    .bind(&row.name)
    .bind(&row.config)
    .bind(&row.secret_enc)
    .bind(row.enabled)
    .bind(row.sync_interval_secs)
    .execute(pool)
    .await
    .map_err(map_unique)?;
    Ok(())
}

fn map_unique(e: sqlx::Error) -> StoreError {
    if let sqlx::Error::Database(d) = &e
        && d.constraint()
            .is_some_and(|c| c.contains("kernel_connector_instances"))
    {
        return StoreError::Unique;
    }
    StoreError::Sqlx(e)
}

/// Patch fields that are `Some`.
#[allow(clippy::too_many_arguments)]
pub async fn update(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
    id: Uuid,
    name: Option<&str>,
    config: Option<&Value>,
    secret_enc: Option<Option<&[u8]>>,
    enabled: Option<bool>,
    sync_interval_secs: Option<Option<i32>>,
) -> Result<bool, StoreError> {
    let n = sqlx::query(
        r#"
        UPDATE kernel_connector_instances SET
            name = COALESCE($3, name),
            config = COALESCE($4, config),
            secret_enc = CASE WHEN $5::bool THEN $6 ELSE secret_enc END,
            enabled = COALESCE($7, enabled),
            sync_interval_secs = CASE WHEN $8::bool THEN $9 ELSE sync_interval_secs END
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(id)
    .bind(name)
    .bind(config)
    .bind(secret_enc.is_some())
    .bind(secret_enc.flatten())
    .bind(enabled)
    .bind(sync_interval_secs.is_some())
    .bind(sync_interval_secs.flatten())
    .execute(pool)
    .await
    .map_err(map_unique)?;
    Ok(n.rows_affected() == 1)
}

/// Delete.
pub async fn delete(pool: &sqlx::PgPool, tenant_id: Uuid, id: Uuid) -> Result<bool, StoreError> {
    let n = sqlx::query("DELETE FROM kernel_connector_instances WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(n.rows_affected() == 1)
}

/// Instances due for scheduled sync.
pub async fn due_for_sync(pool: &sqlx::PgPool) -> Result<Vec<ConnectorInstance>, StoreError> {
    let rows = sqlx::query(
        "SELECT id, tenant_id, connector_type, name, config, secret_enc, enabled,
                sync_interval_secs, last_sync_at, last_error, created_at
         FROM kernel_connector_instances
         WHERE enabled = true AND sync_interval_secs IS NOT NULL
           AND (
             last_sync_at IS NULL
             OR last_sync_at + (sync_interval_secs::bigint * interval '1 second') <= now()
           )",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(map_row).collect()
}

/// Record sync outcome.
pub async fn set_sync_result(
    pool: &sqlx::PgPool,
    id: Uuid,
    error: Option<&str>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE kernel_connector_instances
         SET last_sync_at = now(), last_error = $2
         WHERE id = $1",
    )
    .bind(id)
    .bind(error)
    .execute(pool)
    .await?;
    Ok(())
}

/// All encrypted blobs (rotate-secrets).
pub async fn list_secret_enc(pool: &sqlx::PgPool) -> Result<Vec<(Uuid, Vec<u8>)>, StoreError> {
    let rows = sqlx::query(
        "SELECT id, secret_enc FROM kernel_connector_instances WHERE secret_enc IS NOT NULL",
    )
    .fetch_all(pool)
    .await?;
    let mut out = Vec::new();
    for row in rows {
        let id: Uuid = row.try_get("id")?;
        let blob: Vec<u8> = row.try_get("secret_enc")?;
        out.push((id, blob));
    }
    Ok(out)
}

/// Replace ciphertext after rotation.
pub async fn replace_secret_enc(
    pool: &sqlx::PgPool,
    id: Uuid,
    blob: &[u8],
) -> Result<(), StoreError> {
    sqlx::query("UPDATE kernel_connector_instances SET secret_enc = $2 WHERE id = $1")
        .bind(id)
        .bind(blob)
        .execute(pool)
        .await?;
    Ok(())
}

/// Cursor for `(instance, object)`.
pub async fn get_cursor(
    pool: &sqlx::PgPool,
    instance_id: Uuid,
    object: &str,
) -> Result<Option<String>, StoreError> {
    let v: Option<Option<String>> = sqlx::query_scalar(
        "SELECT cursor FROM kernel_sync_cursors WHERE connector_instance_id = $1 AND object = $2",
    )
    .bind(instance_id)
    .bind(object)
    .fetch_optional(pool)
    .await?;
    Ok(v.flatten())
}

/// Persist cursor in the page transaction.
pub async fn save_cursor(
    tx: &mut PgTransaction<'_>,
    instance_id: Uuid,
    object: &str,
    cursor: Option<&str>,
) -> Result<(), StoreError> {
    sqlx::query(
        r#"
        INSERT INTO kernel_sync_cursors (connector_instance_id, object, cursor, updated_at)
        VALUES ($1, $2, $3, now())
        ON CONFLICT (connector_instance_id, object)
        DO UPDATE SET cursor = EXCLUDED.cursor, updated_at = now()
        "#,
    )
    .bind(instance_id)
    .bind(object)
    .bind(cursor)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
