//! Audit log writes inside the caller's transaction (chapter 22).

use orbiteus_core::{Actor, Principal, new_id};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{PgTransaction, StoreError};

/// Audit outcome stored in `kernel_audit_log.outcome`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Mutation succeeded.
    Ok,
    /// RBAC or auth denied.
    Denied,
    /// Handler error.
    Error,
}

impl Outcome {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Denied => "denied",
            Self::Error => "error",
        }
    }
}

/// One audit row.
pub struct AuditEntry<'a> {
    /// Authenticated principal.
    pub principal: &'a Principal,
    /// Canonical object id or kernel object, if any.
    pub object: Option<&'a str>,
    /// Affected row id.
    pub record_id: Option<Uuid>,
    /// Operation code from chapter 22.
    pub operation: &'a str,
    /// Action id when produced by an action.
    pub action_id: Option<&'a str>,
    /// Result of the attempt.
    pub outcome: Outcome,
    /// Field-level diff (sanitized).
    pub diff: Option<Value>,
    /// Extra JSON (sanitized).
    pub metadata: Value,
}

fn actor_str(actor: Actor) -> &'static str {
    match actor {
        Actor::User => "user",
        Actor::Ai => "ai",
        Actor::System => "system",
    }
}

fn sensitive_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k.contains("password") || k.contains("secret") || k.contains("token") || k.contains("api_key")
}

fn sanitize(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if sensitive_key(&k) {
                    out.insert(k, Value::String("***".into()));
                } else {
                    out.insert(k, sanitize(v));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sanitize).collect()),
        other => other,
    }
}

/// Insert an audit row in the caller's transaction.
pub async fn record(tx: &mut PgTransaction<'_>, entry: AuditEntry<'_>) -> Result<(), StoreError> {
    let id = new_id();
    let diff = entry.diff.map(sanitize);
    let metadata = sanitize(entry.metadata);
    sqlx::query(
        r#"
        INSERT INTO kernel_audit_log (
            id, tenant_id, actor, user_id, request_id, object, record_id,
            operation, action_id, outcome, diff, metadata
        ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
        "#,
    )
    .bind(id)
    .bind(entry.principal.tenant_id)
    .bind(actor_str(entry.principal.actor))
    .bind(entry.principal.user_id)
    .bind(&entry.principal.request_id)
    .bind(entry.object)
    .bind(entry.record_id)
    .bind(entry.operation)
    .bind(entry.action_id)
    .bind(entry.outcome.as_str())
    .bind(diff)
    .bind(metadata)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Write audit when no write transaction was opened (denied / failed reads).
pub async fn record_standalone(pool: &PgPool, entry: AuditEntry<'_>) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    record(&mut tx, entry).await?;
    tx.commit().await?;
    Ok(())
}
