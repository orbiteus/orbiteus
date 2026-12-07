//! Outbox enqueue, claim (`SKIP LOCKED`), retry, crash-reset.

use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::audit::{AuditEntry, Outcome, record};
use crate::error::{PgTransaction, StoreError};
use orbiteus_core::{Actor, AuthMethod, Principal, new_id};

/// One `kernel_outbox` row.
#[derive(Debug, Clone)]
pub struct OutboxRow {
    /// Id.
    pub id: Uuid,
    /// Tenant.
    pub tenant_id: Uuid,
    /// `mail.send` | `connector.call` | `knowledge.ingest`.
    pub kind: String,
    /// Handler payload.
    pub payload: Value,
    /// Status.
    pub status: String,
    /// Attempts so far.
    pub attempts: i32,
    /// Action run, if any.
    pub action_run_id: Option<Uuid>,
}

fn map_row(row: sqlx::postgres::PgRow) -> Result<OutboxRow, StoreError> {
    Ok(OutboxRow {
        id: row.try_get("id")?,
        tenant_id: row.try_get("tenant_id")?,
        kind: row.try_get("kind")?,
        payload: row.try_get("payload")?,
        status: row.try_get("status")?,
        attempts: row.try_get("attempts")?,
        action_run_id: row.try_get("action_run_id")?,
    })
}

/// Insert a pending outbox row in the caller's transaction.
pub async fn enqueue(
    tx: &mut PgTransaction<'_>,
    tenant_id: Uuid,
    kind: &str,
    payload: Value,
    action_run_id: Option<Uuid>,
) -> Result<Uuid, StoreError> {
    let id = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_outbox (id, tenant_id, kind, payload, action_run_id)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(id)
    .bind(tenant_id)
    .bind(kind)
    .bind(payload)
    .bind(action_run_id)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

/// Claim due pending rows (`FOR UPDATE SKIP LOCKED`) and mark `running`.
pub async fn claim(pool: &sqlx::PgPool, limit: i64) -> Result<Vec<OutboxRow>, StoreError> {
    let mut tx = pool.begin().await?;
    let rows = sqlx::query(
        r#"
        WITH due AS (
            SELECT id FROM kernel_outbox
            WHERE status = 'pending' AND next_attempt_at <= now()
            ORDER BY next_attempt_at
            LIMIT $1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE kernel_outbox o
        SET status = 'running', updated_at = now()
        FROM due
        WHERE o.id = due.id
        RETURNING o.id, o.tenant_id, o.kind, o.payload, o.status, o.attempts, o.action_run_id
        "#,
    )
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut out = Vec::new();
    for row in rows {
        out.push(map_row(row)?);
    }
    Ok(out)
}

async fn mark_done_tx(tx: &mut PgTransaction<'_>, id: Uuid) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE kernel_outbox SET status = 'done', last_error = NULL, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Failure: retry or `dead` after 12 attempts (one statement).
pub async fn mark_failure(pool: &sqlx::PgPool, id: Uuid, err: &str) -> Result<String, StoreError> {
    let mut tx = pool.begin().await?;
    let st = mark_failure_tx(&mut tx, id, err).await?;
    tx.commit().await?;
    Ok(st)
}

async fn mark_failure_tx(
    tx: &mut PgTransaction<'_>,
    id: Uuid,
    err: &str,
) -> Result<String, StoreError> {
    let msg: String = err.chars().take(2000).collect();
    let status: String = sqlx::query_scalar(
        r#"
        UPDATE kernel_outbox
        SET attempts = attempts + 1,
            last_error = $2,
            updated_at = now(),
            status = CASE WHEN attempts + 1 >= 12 THEN 'dead' ELSE 'pending' END,
            next_attempt_at = CASE
                WHEN attempts + 1 >= 12 THEN next_attempt_at
                ELSE now() + (
                    LEAST(3600, (5 * power(2, attempts + 1))::int)
                    * interval '1 second'
                )
            END
        WHERE id = $1
        RETURNING status
        "#,
    )
    .bind(id)
    .bind(&msg)
    .fetch_one(&mut **tx)
    .await?;
    Ok(status)
}

/// Put an unhandled kind back to `pending` without burning attempts (T16/T35).
pub async fn defer_unhandled(pool: &sqlx::PgPool, id: Uuid) -> Result<(), StoreError> {
    sqlx::query(
        r#"
        UPDATE kernel_outbox
        SET status = 'pending',
            next_attempt_at = now() + interval '1 hour',
            updated_at = now()
        WHERE id = $1 AND status = 'running'
        "#,
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

fn system_principal(tenant_id: Uuid, request_id: &str) -> Principal {
    Principal {
        user_id: Uuid::nil(),
        tenant_id,
        actor: Actor::System,
        auth: AuthMethod::Bearer,
        is_superadmin: true,
        request_id: request_id.into(),
    }
}

fn effect_op(kind: &str) -> Option<&'static str> {
    match kind {
        "mail.send" => Some("effect.mail_send"),
        "connector.call" => Some("effect.connector_call"),
        "knowledge.ingest" => Some("knowledge.indexed"),
        _ => None,
    }
}

/// Crash recovery: `running` longer than 5 minutes → `pending`.
pub async fn reset_stale_running(pool: &sqlx::PgPool) -> Result<u64, StoreError> {
    let r = sqlx::query(
        r#"
        UPDATE kernel_outbox
        SET status = 'pending', updated_at = now()
        WHERE status = 'running' AND updated_at < now() - interval '5 minutes'
        "#,
    )
    .execute(pool)
    .await?;
    Ok(r.rows_affected())
}

async fn maybe_complete_tx(
    tx: &mut PgTransaction<'_>,
    action_run_id: Uuid,
) -> Result<(), StoreError> {
    let pending: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM kernel_outbox
        WHERE action_run_id = $1 AND status IN ('pending', 'running')
        "#,
    )
    .bind(action_run_id)
    .fetch_one(&mut **tx)
    .await?;
    if pending > 0 {
        return Ok(());
    }
    let dead: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_outbox WHERE action_run_id = $1 AND status = 'dead'",
    )
    .bind(action_run_id)
    .fetch_one(&mut **tx)
    .await?;
    let status = if dead > 0 { "failed" } else { "succeeded" };
    sqlx::query(
        r#"
        UPDATE kernel_action_runs
        SET status = $2, finished_at = now()
        WHERE id = $1 AND status = 'queued'
        "#,
    )
    .bind(action_run_id)
    .bind(status)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Apply handler result, audit `effect.*`, complete the action run — one transaction.
pub async fn finish_claimed(
    pool: &sqlx::PgPool,
    row: &OutboxRow,
    result: Result<(), String>,
) -> Result<String, StoreError> {
    let mut tx = pool.begin().await?;
    let (status, outcome) = match result {
        Ok(()) => {
            mark_done_tx(&mut tx, row.id).await?;
            ("done".into(), Outcome::Ok)
        }
        Err(e) => {
            let st = mark_failure_tx(&mut tx, row.id, &e).await?;
            (st, Outcome::Error)
        }
    };
    if let Some(op) = effect_op(&row.kind) {
        let principal = system_principal(row.tenant_id, &row.id.to_string());
        record(
            &mut tx,
            AuditEntry {
                principal: &principal,
                object: None,
                record_id: Some(row.id),
                operation: op,
                action_id: None,
                outcome,
                diff: None,
                metadata: json!({
                    "to": row.payload.get("to"),
                    "kind": row.kind,
                }),
            },
        )
        .await?;
    }
    if let Some(run) = row.action_run_id {
        maybe_complete_tx(&mut tx, run).await?;
    }
    tx.commit().await?;
    Ok(status)
}

/// Success (tests / callers that already opened a pool).
pub async fn mark_done(pool: &sqlx::PgPool, id: Uuid) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    mark_done_tx(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}
