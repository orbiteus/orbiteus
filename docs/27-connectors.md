# 27 — Connectors

Crate: `orbiteus-connectors`. A connector talks to one kind of source system
(ERP, WMS, CRM…). Connectors are **Rust**. A vendor SDK that exists only
outside Rust is an **external HTTP service** the `http_json` connector calls —
not a Python process inside Orbiteus (ADR-0033).

## Concepts

| Term | Meaning |
|------|---------|
| Connector type | Rust implementation, e.g. `http_json` |
| Connector instance | Row in `kernel_connector_instances`: tenant + type + config + secrets |
| Sync | Pull remote records → upsert canonical object rows |
| Call | Execute a named operation in the source system (write-back or live read) |

## Trait

```rust
#[async_trait::async_trait]
pub trait Connector: Send + Sync + 'static {
    /// Stable type id, e.g. "http_json".
    fn connector_type(&self) -> &'static str;

    /// JSON Schema for `config` (non-secret) and `secrets`.
    fn config_schema(&self) -> serde_json::Value;
    fn secrets_schema(&self) -> serde_json::Value;

    /// Cheap connectivity check used by POST /admin/connectors/{id}/test.
    async fn health(&self, ctx: &ConnectorCtx) -> Result<(), ConnectorError>;

    /// One page of remote records for `remote` (resource name from mapping TOML).
    async fn pull(&self, ctx: &ConnectorCtx, remote: &str, cursor: Option<String>)
        -> Result<PullPage, ConnectorError>;

    /// Named operation (write-back or live query).
    async fn call(&self, ctx: &ConnectorCtx, operation: &str, input: serde_json::Value)
        -> Result<serde_json::Value, ConnectorError>;
}

pub struct ConnectorCtx {
    pub tenant_id: Uuid,
    pub instance_id: Uuid,
    pub instance_name: String,
    pub config: serde_json::Value,
    pub secrets: SecretJson,          // decrypted only in memory
    pub http: reqwest::Client,        // shared client with timeouts
    pub request_id: String,
}

pub struct PullPage {
    pub records: Vec<serde_json::Map<String, serde_json::Value>>,
    pub next_cursor: Option<String>,  // None = done for this run
}

#[derive(thiserror::Error, Debug)]
pub enum ConnectorError {
    #[error("unauthorized at source")] Unauthorized,
    #[error("not found at source")] NotFound,
    #[error("rate limited by source")] RateLimited { retry_after_secs: Option<u64> },
    #[error("invalid input: {0}")] InvalidInput(String),
    #[error("source error: {0}")] Source(String),
    #[error("timeout")] Timeout,
}
```

Registry: `ConnectorRegistry::new()` registers built-in types at startup.
Retryable errors for the outbox: `RateLimited`, `Source`, `Timeout`.

## Built-in reference connector: `http_json`

Generic REST/JSON connector so the first deployments need no custom Rust.

Config:

```json
{
  "base_url": "https://erp.example.com/api",
  "timeout_ms": 10000,
  "resources": {
    "deliveries": { "path": "/deliveries", "cursor_param": "updated_since", "items_field": "data",
                    "next_field": "next_cursor", "page_size_param": "limit", "page_size": 1000 }
  },
  "operations": {
    "create_return": { "method": "POST", "path": "/returns" },
    "stock_level":   { "method": "GET",  "path": "/stock/{sku}" }
  }
}
```

Secrets:

```json
{ "auth": { "type": "bearer", "token": "…" } }
```

`auth.type` ∈ `bearer`, `basic` (`username`, `password`), `header`
(`name`, `value`). Path placeholders `{x}` are filled from `input.x`; the
remaining input is the JSON body (POST/PUT/PATCH) or query string (GET).
Header names/values and auth secrets must not contain CR/LF.

### SSRF (S5.01)

`http_json` resolves `base_url` + relative `path` **before** `reqwest`.
Absolute paths (`http://…`, `//host`) are rejected. Allowed schemes:
`https` always; `http` only in `loopback` mode (tests / local mocks).
Blocked: `file`, `gopher`, link-local `169.254.0.0/16`, RFC1918,
multicast, `.internal` / `metadata` hostnames. Production
(`ORB_ENV=production` or `ORB_CONNECTOR_SSRF=strict`) also requires
`https` and denies loopback. `loopback` mode still allows `127.0.0.1`
for compose mocks.

## Sync

Mapping comes from `modules/<name>/connectors/<connector_type>.toml`
([18-module-format.md](./18-module-format.md)).

```
every 30s scheduler tick (each replica):
  for instance in enabled instances with sync_interval_secs
       where last_sync_at is null or last_sync_at + interval <= now():
    if not SET orb:lock:sync:<id> <replica-token> NX PX 300000: continue
    start heartbeat task: every 60s PEXPIRE lock 300000 (only if value == replica-token);
                          heartbeat failure ⇒ cancel this sync run
    for mapping in mappings for instance.connector_type:
      cursor = kernel_sync_cursors[(instance, mapping.object)]
      loop:
        page = connector.pull(ctx, mapping.remote, cursor)        # page size: connector config, default 1000
        refs = resolve all refs.* of the page in ONE query per ref field
               (SELECT source_id, id FROM m_<target> WHERE tenant_id=$1 AND source_system=$2
                AND source_id = ANY($3))
        BEGIN
          one multi-row statement for the whole page (QueryBuilder::push_values):
            INSERT INTO m_<object> (...) VALUES (...), (...), …
            ON CONFLICT (tenant_id, source_system, source_id) DO UPDATE
              SET <mapped columns> = EXCLUDED.<…>, source_synced_at = now(), updated_at = now()
              WHERE (m.<mapped columns>) IS DISTINCT FROM (EXCLUDED.<mapped columns>)
            RETURNING (xmax = 0) AS inserted
          save cursor = page.next_cursor (if any)                   # same tx ⇒ crash-safe resume
        COMMIT
        count inserted / updated / unchanged / unresolved
        mark object:<object> as dirty for realtime (coalesced, see below)
        if page.next_cursor is None: break
    update last_sync_at, last_error; audit ONE connector.sync row (counts per object)
    stop heartbeat; DEL lock only if value == replica-token
```

- Sync writes use `actor = system`; RBAC is not applied (system process),
  tenant isolation is.
- **Unchanged records are not touched** (`IS DISTINCT FROM` guard): their
  `updated_at` — and therefore their `ETag` — stays the same, so a sync never
  breaks a user's in-flight edit with a spurious `412`.
- **Audit is aggregated**: bulk sync writes one `connector.sync` audit row
  per run with counts, not one row per record (millions of rows would make
  the audit log the largest table). Per-record history of synced data lives
  in the source system. This is the only exception to per-mutation audit
  ([pre-prompt.md](./pre-prompt.md) rule 3).
- **Realtime is coalesced**: at most one `object:<object>` event per object
  per **5 seconds** during a sync run, plus one at the end — clients refetch
  at most every 5 s even during an 8-million-row backfill.
- **Resumable**: the cursor is committed with each page, so a crash or
  deploy resumes from the last committed page.
- Page size comes from the connector config (`http_json`: resource
  `page_size`, default 1000, max 5000). The connector must honour source
  rate limits (`RateLimited { retry_after_secs }` ⇒ sleep, then retry the
  same page; does not fail the run).
- Sync **does not delete** canonical rows missing at the source; it can set
  `active = false` only if the mapping sets `deactivate_missing = true`
  (full-sync resources only).
- Fields mapped from the source should be `readonly = true` in the model so
  users do not edit data that the next sync overwrites.

## Admin API

See [19-api-contract.md](./19-api-contract.md) `/admin/connectors*`.
Create body:

```json
{ "connector_type": "http_json", "name": "erp-main", "config": { … },
  "secrets": { … }, "sync_interval_secs": 300, "enabled": true }
```

`secrets` are encrypted with `ORB_SECRETS_KEY` (AES-256-GCM, random 12-byte
nonce prepended) and are **never** returned by the API (`"secrets_set": true`).
Outbound HTTPS uses rustls **aws-lc-rs** with hybrid ML-KEM
([45](./45-pqc.md)).

## Required tests

1. `http_json` against a local mock server (wiremock-style via `axum` test
   server): pull with cursor pagination, call with path placeholder.
2. Sync upsert is idempotent (run twice ⇒ same row count, second run
   reports all rows `unchanged` and no `updated_at` changes).
3. Secrets never appear in API responses or logs.
4. Two replicas do not sync the same instance concurrently (lock), and a
   sync longer than the lock TTL keeps the lock via heartbeat.
5. Kill the sync mid-run ⇒ next run resumes from the committed cursor.
6. Source returns 429 ⇒ the same page is retried after `retry_after`.
