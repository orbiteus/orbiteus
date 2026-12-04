# 29 — Errors and observability

## Error body (RFC 9457)

`Content-Type: application/problem+json`

```json
{
  "type": "https://orbiteus.dev/problems/validation.failed",
  "title": "Validation failed",
  "status": 422,
  "code": "validation.failed",
  "detail": "2 fields are invalid.",
  "request_id": "0193a8f0-…",
  "errors": [
    { "pointer": "/number", "message": "is required" },
    { "pointer": "/status", "message": "must be one of: expected, received, closed" }
  ]
}
```

- `code` is the stable machine identifier; clients switch on `code`, never
  on `title` or `detail`.
- `errors` only for validation codes. `pointer` is a JSON Pointer into the
  request body (or `/input/...` for actions).
- Never include SQL, stack traces, secrets, or other tenants' data.

## Error code catalogue

| `code` | HTTP | Meaning |
|--------|------|---------|
| `auth.unauthenticated` | 401 | No or invalid credentials |
| `auth.session_expired` | 401 | Access token expired (SPA should refresh) |
| `auth.invalid_credentials` | 401 | Login failed |
| `auth.csrf` | 403 | CSRF header missing or mismatch |
| `rbac.forbidden` | 403 | Not allowed |
| `object.unknown` | 404 | Unknown module/object |
| `object.not_found` | 404 | Record missing or not visible |
| `action.not_found` | 404 | Unknown action or not invocable |
| `validation.query` | 400 | Bad list query parameter |
| `validation.body` | 400 | Malformed JSON |
| `validation.failed` | 422 | Field or input validation |
| `unique.violation` | 409 | Unique constraint |
| `idempotency.conflict` | 409 | Key reused with different body |
| `idempotency.in_progress` | 409 | Same key still running |
| `action.confirmation_required` | 409 | Two-step confirmation |
| `action.confirmation_mismatch` | 409 | Token/input mismatch or expired |
| `rate_limit.exceeded` | 429 | Too many requests |
| `action.timeout` | 504 | Handler exceeded deadline |
| `connector.unavailable` | 503 | Source system error/timeout |
| `precondition.failed` | 412 | `If-Match` ETag is stale |
| `auth.oidc_state` | 400 | SSO state/cookie mismatch or expired |
| `auth.oidc_email_unverified` | 403 | IdP says email not verified |
| `auth.oidc_domain` | 403 | Email domain not allowed |
| `auth.oidc_no_account` | 403 | No account and JIT disabled |
| `knowledge.unsupported_format` | 415 | Upload type not supported |
| `knowledge.too_large` | 413 / ingest | File > max bytes, or > 2,000 chunks |
| `knowledge.empty` | ingest | No text extracted (document `error`) |
| `knowledge.embedding_dimension` | ingest | Provider returned ≠ 1024 dims |
| `knowledge.embedding_unavailable` | ingest / 503 on search | Embeddings provider failing |
| `internal` | 500 | Bug — logged with full context |

`ingest` = recorded in the document's `error` field, not returned as an
HTTP response.

Module-specific codes use the module prefix: `inbound.no_shortages`.

### Rust mapping

```rust
pub enum ApiError {
    Unauthenticated, SessionExpired, InvalidCredentials, Csrf, Forbidden,
    UnknownObject, NotFound, ActionNotFound,
    BadQuery(String), BadBody(String), Validation(Vec<FieldError>),
    Unique(String), IdempotencyConflict, IdempotencyInProgress,
    ConfirmationRequired { run_id: Uuid, token: String, summary: String },
    ConfirmationMismatch, RateLimited { retry_after: u64 },
    WorkerUnavailable, WorkerError(String), WorkerProtocol, Timeout,
    ConnectorUnavailable, PreconditionFailed { etag: String },
    UnsupportedFormat, PayloadTooLarge, EmbeddingsUnavailable,
    OidcState, OidcEmailUnverified, OidcDomain, OidcNoAccount,
    Domain { code: String, status: u16, title: String },
    Internal(anyhow::Error),   // only variant that logs at error level
}
```

## Logging

JSON lines (`tracing-subscriber` JSON formatter). Every request span has:

| Field | Example |
|-------|---------|
| `request_id` | `0193a8f0-…` |
| `method`, `path` (route template, e.g. `/api/v2/objects/{module}/{object}`) | |
| `status`, `latency_ms` | |
| `tenant_id`, `user_id`, `actor` | after auth |
| `action_id` | for action calls |

Levels: `error` = bug or data-loss risk; `warn` = degraded (Redis down,
retrying connector); `info` = one line per request + lifecycle events;
`debug` = SQL timings, RBAC decisions (never values).

Never log: request bodies, passwords, tokens, cookie values, connector
secrets, `sensitive` fields.

## Metrics (`/metrics`, Prometheus text)

| Metric | Type | Labels |
|--------|------|--------|
| `orb_http_requests_total` | counter | `method`, `route`, `status` |
| `orb_http_request_duration_seconds` | histogram | `method`, `route` |
| `orb_action_invocations_total` | counter | `action_id`, `outcome` |
| `orb_action_duration_seconds` | histogram | `action_id` |
| `orb_kernel_worker_jobs_total` | counter | `kind`, `outcome` |
| `orb_outbox_pending` | gauge | `kind` |
| `orb_outbox_dead_total` | counter | `kind` |
| `orb_connector_sync_records_total` | counter | `connector_type`, `object` |
| `orb_mcp_tool_calls_total` | counter | `tool`, `outcome` |
| `orb_rbac_denied_total` | counter | `object`, `op` |
| `orb_knowledge_searches_total` | counter | `mode` (`vector`, `fulltext`), `surface` (`rest`, `mcp`) |
| `orb_knowledge_ingest_total` | counter | `outcome` (`ready`, `failed`) |
| `orb_knowledge_embedding_seconds` | histogram | — |
| `orb_db_pool_connections` | gauge | `state` (`idle`, `used`) |

No tenant or user ids as labels (cardinality).

## Tracing (optional)

`ORB_OTEL_ENDPOINT` set ⇒ OTLP/HTTP export via `opentelemetry`. Spans:
HTTP request, SQL statement (statement name only), connector call, outbox
job. `traceparent` is propagated to connectors.

## Health

- `/health/live` ⇒ `200 {"status":"ok"}` if the process runs.
- `/health/ready` ⇒ `200` if `SELECT 1` and Redis `PING` succeed within
  1 s each, else `503` with `{"db":"ok|down","redis":"ok|down"}`.
