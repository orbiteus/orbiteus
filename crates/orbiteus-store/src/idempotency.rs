//! Idempotency-Key store (chapter 22).

use serde_json::Value;
use uuid::Uuid;

use crate::error::{PgTransaction, StoreError};

/// Row in `kernel_idempotency`.
#[derive(Debug, Clone)]
pub struct IdempotencyRow {
    /// Hash of method + path + body.
    pub request_hash: String,
    /// Stored HTTP status; `None` while in progress.
    pub response_status: Option<i32>,
    /// Stored body for replay.
    pub response_body: Option<Value>,
}

/// Look up a key for this tenant/user.
pub async fn fetch(
    tx: &mut PgTransaction<'_>,
    tenant_id: Uuid,
    user_id: Uuid,
    key: &str,
) -> Result<Option<IdempotencyRow>, StoreError> {
    let row: Option<(String, Option<i32>, Option<Value>)> = sqlx::query_as(
        r#"
        SELECT request_hash, response_status, response_body
        FROM kernel_idempotency
        WHERE tenant_id = $1 AND user_id = $2 AND key = $3
        "#,
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(
        |(request_hash, response_status, response_body)| IdempotencyRow {
            request_hash,
            response_status,
            response_body,
        },
    ))
}

/// Insert in-progress row (`response_status` null). Unique PK races are sqlx errors.
pub async fn insert_started(
    tx: &mut PgTransaction<'_>,
    tenant_id: Uuid,
    user_id: Uuid,
    key: &str,
    request_hash: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        r#"
        INSERT INTO kernel_idempotency (tenant_id, user_id, key, request_hash)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(key)
    .bind(request_hash)
    .execute(&mut **tx)
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(d) = &e
            && d.code().as_deref() == Some("23505")
        {
            return StoreError::Unique;
        }
        StoreError::Sqlx(e)
    })?;
    Ok(())
}

/// Persist a 2xx/4xx response for replay.
pub async fn store_response(
    tx: &mut PgTransaction<'_>,
    tenant_id: Uuid,
    user_id: Uuid,
    key: &str,
    status: i32,
    body: Value,
) -> Result<(), StoreError> {
    sqlx::query(
        r#"
        UPDATE kernel_idempotency
        SET response_status = $4, response_body = $5
        WHERE tenant_id = $1 AND user_id = $2 AND key = $3
        "#,
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(key)
    .bind(status)
    .bind(body)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Drop the key after a 5xx so the client may retry.
pub async fn delete_key(
    tx: &mut PgTransaction<'_>,
    tenant_id: Uuid,
    user_id: Uuid,
    key: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        "DELETE FROM kernel_idempotency WHERE tenant_id = $1 AND user_id = $2 AND key = $3",
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(key)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Drop keys older than 24 h (hourly job).
pub async fn cleanup_expired(pool: &sqlx::PgPool) -> Result<u64, StoreError> {
    let res = sqlx::query(
        "DELETE FROM kernel_idempotency WHERE created_at < now() - interval '24 hours'",
    )
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}
