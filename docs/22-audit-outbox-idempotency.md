# 22 — Audit, outbox, idempotency

Crate: `orbiteus-store`. All three write inside the caller's transaction.

## Audit

### API

```rust
pub struct AuditEntry<'a> {
    pub principal: &'a Principal,
    pub object: Option<&'a str>,       // "inbound.delivery" | "kernel.user" | None
    pub record_id: Option<Uuid>,
    pub operation: &'a str,            // table below
    pub action_id: Option<&'a str>,
    pub outcome: Outcome,              // Ok | Denied | Error
    pub diff: Option<serde_json::Value>,
    pub metadata: serde_json::Value,
}

pub async fn record(tx: &mut PgTransaction<'_>, entry: AuditEntry<'_>) -> Result<(), StoreError>;
```

Denied and failed requests that never opened a write transaction call
`record_standalone(pool, entry)`.

### Operations

| `operation` | Written by | `diff` |
|-------------|-----------|--------|
| `create` | object create | `{ field: [null, new] }` |
| `update` | object update | only changed fields `{ field: [old, new] }` |
| `delete` | soft delete | `{ "active": [true, false] }` |
| `action.invoke` | every action call | none; `metadata.input` (sanitized) |
| `action.confirm_requested` | confirm step 1 | none |
| `effect.connector_call` | outbox drain | none; `metadata.operation`, `status` |
| `effect.mail_send` | outbox drain | none; `metadata.to` |
| `auth.login` / `auth.login_failed` / `auth.logout` | auth | none |
| `auth.refresh_reuse` | auth | none |
| `auth.token_created` / `auth.token_revoked` | PAT | none |
| `admin.roles_changed` | admin | `{ "roles": [old, new] }` |
| `admin.user_created` / `admin.user_updated` | admin | changed fields |
| `admin.setting_changed` | admin | `{ "<key>": [old, new] }` |
| `connector.sync` | scheduler | none; per-object counts (`inserted`, `updated`, `unchanged`, `unresolved`) in metadata — the **only** audit row for bulk sync writes |
| `knowledge.indexed` | ingest job | none; `metadata.chunk_count`, `mode` |

Record-level rows (`create`/`update`/`delete`) produced by an action carry
`action_id`; see [24-actions-runtime.md](./24-actions-runtime.md#audit-rows-written-by-actions).

### Sanitizing

- Fields with `sensitive = true` ⇒ value replaced by `"***"` in `diff` and
  `metadata.input`.
- Keys matching `(?i)password|secret|token|api_key` ⇒ `"***"`.
- `metadata` always includes `ip` and `user_agent` when available, and
  `mcp_client` (name/version from MCP `initialize`) for MCP calls.

### Retention

Per-tenant setting `audit.retention_days` (≥ 30, absent = keep forever);
daily prune job; `auth.*` and `admin.*` rows kept ≥ 365 days. Procedure:
[36-operations-runbook.md](./36-operations-runbook.md#audit-retention).

## Outbox

Used for side effects that must survive crashes: `mail.send`,
`connector.call` (async mode), `knowledge.ingest`. Outbound webhooks are
2.1 backlog ([ADR-0030](./adr/0030-scope-2-0-0.md)).

### Enqueue

```rust
pub async fn enqueue(tx: &mut PgTransaction<'_>, tenant_id: Uuid, kind: &str,
                     payload: serde_json::Value, action_run_id: Option<Uuid>) -> Result<Uuid, StoreError>;
```

### Drain loop (in `orbiteusd serve`, every replica)

```
every 1s:
  BEGIN
  SELECT * FROM kernel_outbox
   WHERE status = 'pending' AND next_attempt_at <= now()
   ORDER BY next_attempt_at
   LIMIT 50
   FOR UPDATE SKIP LOCKED;
  UPDATE … SET status = 'running', updated_at = now();
  COMMIT
  for each row (concurrently, max 8):
     execute handler(kind)
     success ⇒ status='done'
     failure ⇒ attempts += 1
               if attempts >= 12 ⇒ status='dead'
               else status='pending', next_attempt_at = now() + min(5s * 2^attempts, 1h)
               last_error = message (max 2000 chars)
     write audit effect.* row
     if action_run_id ⇒ update kernel_action_runs (succeeded/failed) when all its rows finished
```

Rows stuck in `running` for > 5 minutes are reset to `pending` on startup
and every minute (crash recovery).

### Handlers

| `kind` | Payload | Handler |
|--------|---------|---------|
| `mail.send` | `{ to: [..], subject, text, html? }` | `lettre` SMTP; no SMTP URL ⇒ log + done |
| `connector.call` | `{ connector_instance_id, operation, input }` | `ConnectorRegistry::call` |
| `knowledge.ingest` | `{ document_id }` | extract → chunk → embed ([35-knowledge-layer.md](./35-knowledge-layer.md)); concurrency `ORB_KNOWLEDGE_CONCURRENCY` |

## Idempotency

Middleware in `orbiteus-http` for mutating routes and `/actions/*`.

```
key = header Idempotency-Key (absent ⇒ skip, except MCP which always sets one)
hash = sha256(method + " " + path + "\n" + body)
row = SELECT … FROM kernel_idempotency WHERE (tenant_id, user_id, key)
if row exists:
    if row.request_hash != hash ⇒ 409 idempotency.conflict
    if row.response_status is null ⇒ 409 idempotency.in_progress
    else replay stored status + body, header Idempotent-Replayed: true
else:
    INSERT row with response_status null (unique PK prevents races)
    run handler
    UPDATE row SET response_status, response_body   (only 2xx and 4xx; on 5xx DELETE the row)
```

Cleanup: rows older than 24 h deleted every hour by the kernel.
