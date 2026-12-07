//! `kernel_action_runs`.

use serde_json::Value;
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{PgTransaction, StoreError};

/// Persisted run.
#[derive(Debug, Clone)]
pub struct ActionRun {
    /// Id.
    pub id: Uuid,
    /// Tenant.
    pub tenant_id: Uuid,
    /// Action id.
    pub action_id: String,
    /// Caller.
    pub user_id: Uuid,
    /// Actor wire value.
    pub actor: String,
    /// Status.
    pub status: String,
    /// Input JSON.
    pub input: Value,
    /// Output JSON.
    pub output: Option<Value>,
    /// Error JSON.
    pub error: Option<Value>,
    /// Confirm token hash.
    pub confirm_token_hash: Option<String>,
    /// Confirm expiry.
    pub confirm_expires_at: Option<OffsetDateTime>,
    /// Request id.
    pub request_id: String,
    /// Created.
    pub created_at: OffsetDateTime,
    /// Finished.
    pub finished_at: Option<OffsetDateTime>,
}

fn map_row(row: sqlx::postgres::PgRow) -> Result<ActionRun, StoreError> {
    Ok(ActionRun {
        id: row.try_get("id")?,
        tenant_id: row.try_get("tenant_id")?,
        action_id: row.try_get("action_id")?,
        user_id: row.try_get("user_id")?,
        actor: row.try_get("actor")?,
        status: row.try_get("status")?,
        input: row.try_get("input")?,
        output: row.try_get("output")?,
        error: row.try_get("error")?,
        confirm_token_hash: row.try_get("confirm_token_hash")?,
        confirm_expires_at: row.try_get("confirm_expires_at")?,
        request_id: row.try_get("request_id")?,
        created_at: row.try_get("created_at")?,
        finished_at: row.try_get("finished_at")?,
    })
}

/// Insert awaiting confirmation.
#[allow(clippy::too_many_arguments)]
pub async fn insert(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
    tenant_id: Uuid,
    action_id: &str,
    user_id: Uuid,
    actor: &str,
    status: &str,
    input: &Value,
    confirm_token_hash: Option<&str>,
    confirm_expires_at: Option<OffsetDateTime>,
    request_id: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        r#"
        INSERT INTO kernel_action_runs (
            id, tenant_id, action_id, user_id, actor, status, input,
            confirm_token_hash, confirm_expires_at, request_id
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
        "#,
    )
    .bind(id)
    .bind(tenant_id)
    .bind(action_id)
    .bind(user_id)
    .bind(actor)
    .bind(status)
    .bind(input)
    .bind(confirm_token_hash)
    .bind(confirm_expires_at)
    .bind(request_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Load by id (tenant scoped).
pub async fn get(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
    id: Uuid,
) -> Result<Option<ActionRun>, StoreError> {
    let row = sqlx::query(
        r#"
        SELECT id, tenant_id, action_id, user_id, actor, status, input, output, error,
               confirm_token_hash, confirm_expires_at, request_id, created_at, finished_at
        FROM kernel_action_runs WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(pool)
    .await?;
    row.map(map_row).transpose()
}

/// Load by confirm token hash.
pub async fn get_by_confirm_hash(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
    user_id: Uuid,
    hash: &str,
) -> Result<Option<ActionRun>, StoreError> {
    let row = sqlx::query(
        r#"
        SELECT id, tenant_id, action_id, user_id, actor, status, input, output, error,
               confirm_token_hash, confirm_expires_at, request_id, created_at, finished_at
        FROM kernel_action_runs
        WHERE tenant_id = $1 AND user_id = $2 AND confirm_token_hash = $3
        "#,
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(hash)
    .fetch_optional(pool)
    .await?;
    row.map(map_row).transpose()
}

/// Mark running.
pub async fn set_running(tx: &mut PgTransaction<'_>, id: Uuid) -> Result<(), StoreError> {
    sqlx::query("UPDATE kernel_action_runs SET status = 'running' WHERE id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Finish.
pub async fn finish(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
    status: &str,
    output: Option<&Value>,
    error: Option<&Value>,
) -> Result<(), StoreError> {
    sqlx::query(
        r#"
        UPDATE kernel_action_runs
        SET status = $2, output = $3, error = $4,
            finished_at = CASE WHEN $2 IN ('succeeded', 'failed') THEN now() ELSE finished_at END,
            confirm_token_hash = NULL, confirm_expires_at = NULL
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(status)
    .bind(output)
    .bind(error)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// If the run is still `running`, mark `failed` (timeout / handler error after persist).
pub async fn fail_if_running(
    pool: &sqlx::PgPool,
    id: Uuid,
    error: &Value,
) -> Result<bool, StoreError> {
    let n = sqlx::query(
        r#"
        UPDATE kernel_action_runs
        SET status = 'failed', error = $2, finished_at = now(),
            confirm_token_hash = NULL, confirm_expires_at = NULL
        WHERE id = $1 AND status = 'running'
        "#,
    )
    .bind(id)
    .bind(error)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(n > 0)
}

/// List newest first.
#[allow(clippy::too_many_arguments)]
pub async fn list(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
    user_id: Option<Uuid>,
    action_id: Option<&str>,
    status: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ActionRun>, StoreError> {
    let rows = sqlx::query(
        r#"
        SELECT id, tenant_id, action_id, user_id, actor, status, input, output, error,
               confirm_token_hash, confirm_expires_at, request_id, created_at, finished_at
        FROM kernel_action_runs
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR user_id = $2)
          AND ($3::text IS NULL OR action_id = $3)
          AND ($4::text IS NULL OR status = $4)
        ORDER BY created_at DESC
        LIMIT $5 OFFSET $6
        "#,
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(action_id)
    .bind(status)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;
    let mut out = Vec::new();
    for row in rows {
        out.push(map_row(row)?);
    }
    Ok(out)
}
