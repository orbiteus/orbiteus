//! Outbox enqueue (drain loop is T03+).

use serde_json::Value;
use uuid::Uuid;

use crate::error::{PgTransaction, StoreError};
use orbiteus_core::new_id;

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
