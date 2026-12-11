# 19 — REST API contract (`/api/v2`)

Base: `{ORB_PUBLIC_URL}/api/v2`. JSON only (`Content-Type: application/json`).
Every response carries header `X-Request-Id` (echoes the request header if
present and ≤ 64 chars of `[A-Za-z0-9_-]`, otherwise a new UUIDv7).

## Endpoint index

### Auth — [20-auth-sessions.md](./20-auth-sessions.md)

| Method | Path | Auth |
|--------|------|------|
| POST | `/auth/login` | none |
| POST | `/auth/logout` | cookie/bearer |
| POST | `/auth/refresh` | `orb_rt` cookie |
| GET | `/auth/me` | any |
| POST | `/auth/password` | any (change own password) |
| POST | `/auth/totp/enroll` | any |
| POST | `/auth/totp/confirm` | any |
| POST | `/auth/totp/disable` | any |
| GET | `/auth/tokens` | cookie |
| POST | `/auth/tokens` | cookie |
| DELETE | `/auth/tokens/{id}` | cookie |
| GET | `/auth/oauth-grants` | cookie (MCP apps connected via OAuth) |
| DELETE | `/auth/oauth-grants/{id}` | cookie |
| GET | `/auth/oidc/config` | none |
| GET | `/auth/oidc/start` | none (browser redirect) |
| GET | `/auth/oidc/callback` | none (browser redirect) |

### Objects (generic, every registered object)

| Method | Path | Permission |
|--------|------|-----------|
| GET | `/objects/{module}/{object}` | `<module>.<object>:read` |
| GET | `/objects/{module}/{object}/{id}` | `:read` |
| POST | `/objects/{module}/{object}` | `:create` |
| PATCH | `/objects/{module}/{object}/{id}` | `:update` |
| DELETE | `/objects/{module}/{object}/{id}` | `:delete` (soft) |

### Actions — [24-actions-runtime.md](./24-actions-runtime.md)

| Method | Path | Permission |
|--------|------|-----------|
| GET | `/actions` | lists actions the principal may invoke |
| POST | `/actions/{action_id}` | action `requires` |
| GET | `/action-runs` | own runs; `?all=true` = whole tenant (superadmin / `kernel.admin`). Filters `action_id`, `status`, `limit` (≤ 100), `offset`; newest first |
| GET | `/action-runs/{id}` | own run, or superadmin / `kernel.admin` |

### Knowledge — [35-knowledge-layer.md](./35-knowledge-layer.md)

| Method | Path | Permission |
|--------|------|-----------|
| POST | `/knowledge/search` | `knowledge.document:read` |
| POST | `/knowledge/documents/upload` (multipart) | `knowledge.document:create` |
| GET | `/knowledge/documents/{id}/file` | `knowledge.document:read` |
| POST | `/knowledge/documents/{id}/reindex` | `knowledge.document:update` |

Collections and document metadata use the generic object endpoints
(`/objects/knowledge/collection`, `/objects/knowledge/document`).

### Parity endpoints — [38](./38-parity-features.md), [39](./39-parity-features-product.md)

| Method | Path | Spec |
|--------|------|------|
| GET | `/objects/{m}/{o}?expand=a,b` (also on get) | F2 |
| GET | `/objects/{m}/{o}/aggregate` | F3 |
| POST | `/objects/{m}/{o}/semantic-search` | F17 |
| GET/POST | `/objects/{m}/{o}/{id}/attachments` | F8 |
| GET / DELETE | `/attachments/{id}/download`, `/attachments/{id}` | F8 |
| POST | `/attachments/{id}/to-knowledge` | F8 |
| GET/POST | `/objects/{m}/{o}/{id}/comments` | F11 |
| GET | `/objects/{m}/{o}/{id}/share-links` | F11 |
| POST / DELETE | `/share-links`, `/share-links/{id}` | F11 |
| POST | `/portal/exchange`; GET `/portal/record`; GET/POST `/portal/comments`, `/portal/attachments`; GET `/portal/attachments/{id}/download` | F11 |
| POST | `/auth/password/forgot`, `/auth/password/reset` | F12 |
| GET | `/agents`; POST `/agents/{code}/runs` | F10 |
| GET | `/agent-runs`, `/agent-runs/{id}`; POST `/agent-runs/{id}/cancel` | F10 |
| GET | `/branding`, `/branding/logo` (public) | F15 + instance identity (40) |
| * | `/admin/modules`, `/admin/schedules`, `/admin/webhooks`, `/admin/attachments`, `/admin/sequences`, `/admin/ai/credentials`, `/admin/agents`, `/admin/mail`, `/admin/branding` | F13, F6, F7, F8, F4, F9, F10, F14, F15 |

Agent run events are written in-process by `orbiteus-ai` (no internal Python callback).

### Schema

| Method | Path | Returns |
|--------|------|---------|
| GET | `/schema/objects` | objects + fields the principal can read (no menus) |

Response:

```json
{
  "items": [
    {
      "id": "inbound.delivery",
      "label": "Delivery",
      "description": "Inbound delivery document (goods receipt) from a supplier.",
      "title_field": "number",
      "ops": ["read"],
      "fields": [
        { "name": "number", "type": "string", "label": "Number", "required": true,
          "readonly": true, "searchable": true, "max_length": 64 },
        { "name": "supplier_id", "type": "ref", "ref": "inbound.supplier", "required": true, "readonly": true },
        { "name": "status", "type": "enum", "values": ["expected", "received", "closed"], "readonly": true }
      ]
    }
  ]
}
```

`ops` lists what this principal may do. Fields with `sensitive = true` are
listed (so forms can render them) but their values follow normal read rules.

### Admin (superadmin or role `kernel.admin`)

| Method | Path |
|--------|------|
| GET/POST | `/admin/users` |
| GET/PATCH | `/admin/users/{id}` |
| PUT | `/admin/users/{id}/roles` (body `{ "roles": ["inbound.clerk"] }`) |
| GET | `/admin/roles` (all roles from all enabled modules + `kernel.admin`) |
| GET | `/admin/audit` (filters: `object`, `record_id`, `user_id`, `actor`, `operation`, `from`, `to`, `limit` ≤ 200, `offset`) |
| GET | `/admin/settings` |
| PUT | `/admin/settings/{key}` (body `{ "value": … }`; allowed keys below) |
| GET/POST | `/admin/connectors` |
| GET/PATCH/DELETE | `/admin/connectors/{id}` |
| POST | `/admin/connectors/{id}/sync` (trigger now) |
| POST | `/admin/connectors/{id}/test` (health) |

All admin endpoints act inside the caller's tenant only.

#### Users

`POST /admin/users`

```json
{ "email": "ben@acme.com", "name": "Ben Nowak", "password": "at-least-12-chars",
  "language": "pl", "timezone": "Europe/Warsaw", "roles": ["inbound.clerk"],
  "is_superadmin": false }
```

- `password` optional: omitted ⇒ account is SSO-only (`!sso`) — valid only
  when OIDC is configured, else `422`.
- `is_superadmin: true` allowed only for superadmin callers.
- Unknown role ⇒ `422`. Duplicate email ⇒ `409 unique.violation`.
- Response `201`:

```json
{ "id": "…", "email": "ben@acme.com", "name": "Ben Nowak", "active": true,
  "is_superadmin": false, "language": "pl", "timezone": "Europe/Warsaw",
  "roles": ["inbound.clerk"], "totp_enabled": false, "sso_only": false,
  "last_login_at": null, "created_at": "…" }
```

`PATCH /admin/users/{id}` accepts `name`, `language`, `timezone`, `active`,
`password` (reset). Setting `active=false` revokes all sessions and PATs of
the user. Users cannot deactivate themselves.

#### Settings keys

| Key | Value | Effect |
|-----|-------|--------|
| `audit.retention_days` | integer ≥ 30 or `null` | [36-operations-runbook.md](./36-operations-runbook.md) |
| `mail.reply_to` | email or `null` | Reply-To header for outgoing mail |

Unknown keys ⇒ `422`.

### System (no `/api/v2` prefix where noted)

| Method | Path | Auth |
|--------|------|------|
| GET | `/health/live` | none |
| GET | `/health/ready` | none (checks DB + Redis) |
| GET | `/metrics` | none, bind to internal network in prod |
| GET | `/api/v2/openapi.json` | none |
| GET | `/api/v2/docs` | none — Swagger UI |
| GET | `/api/v2/redoc` | none — ReDoc |
| GET | `/api/v2/system/status` | any — see below |
| GET | `/api/v2/realtime/sse` | cookie/bearer (`topics=object:*,agent-run:*`) |
| ANY | `/mcp` | bearer — [25-mcp-server.md](./25-mcp-server.md) |

`GET /api/v2/system/status`:

```json
{
  "version": "2.0.0",
  "modules": [ { "name": "inbound", "version": "0.1.0" }, { "name": "knowledge", "version": "2.0.0" } ],
  "components": [
    { "id": "rust", "status": "ok" },
    { "id": "axum", "status": "ok" },
    { "id": "seaorm", "status": "ok" },
    { "id": "sqlx", "status": "ok" },
    { "id": "postgres", "status": "ok" },
    { "id": "redis", "status": "ok" },
    { "id": "nextjs", "status": "ok" }
  ],
  "kernel_worker": "ok",
  "embeddings": { "mode": "vector", "model": "text-embedding-3-small" },
  "knowledge": { "pending_documents": 0, "failed_documents": 0, "stale_chunks": 0 },
  "outbox": { "pending": 0, "dead": 0 },
  "oidc": true
}
```

Tiles follow [ADR-0033](./adr/0033-system-status-rust-next.md) / [ADR-0034](./adr/0034-axum-seaorm-substrate.md).
`kernel_worker` ∈ `ok` | `down` (the Rust outbox process). `embeddings.mode` ∈ `vector` |
`fulltext`. The `knowledge` and `outbox` counters are returned only to
superadmin / `kernel.admin` (others get `null`). No Python component ids.

## List query

`GET /api/v2/objects/base/company?country=PL&created_at__gte=2026-11-01T00:00:00Z&sort=-created_at&limit=50&offset=0&q=Acme`

| Parameter | Rule |
|-----------|------|
| `<field>=v` | equals |
| `<field>__ne=v` | not equal |
| `<field>__gt` `__gte` `__lt` `__lte` | comparison (int, decimal, date, datetime) |
| `<field>__in=a,b,c` | IN (max 500 values) |
| `<field>__contains=v` | `ILIKE '%v%'` (string, text) — escape `%` and `_` |
| `<field>__startswith=v` | `ILIKE 'v%'` |
| `<field>__isnull=true\|false` | IS [NOT] NULL |
| `q=v` | OR of `ILIKE '%v%'` over `searchable` fields. Default `count=none` (no capped `COUNT`); pass `count=capped` if the UI needs a total. |
| `active=false` | include soft-deleted only; default filter is `active=true` |
| `sort=a,-b` | comma list, `-` = DESC; only declared or system fields |
| `limit` | default 50, max 500 |
| `offset` | default 0, **max 10,000** (deeper ⇒ `400 validation.query`; narrow the filter instead) |
| `count` | `capped` (default) \| `exact` \| `none` — see below |

### Counting on large tables

Default list `count` is `capped` (exact up to 10,000). Point lookups
(`limit=1` plus equality filters, no `q`) skip `ORDER BY` and the count
query unless `sort` / `count` are set explicitly. `q=` searches skip the
count unless `count=` is set. `GET /api/v2/objects/{m}/{o}/{id}`
is a primary-key read, not a list.

`total` costs a `COUNT(*)` over matching rows. On tables with
millions of rows (e.g. synced leads) that is the slowest part of a list call.

| `count` | `total` in response | SQL |
|---------|---------------------|-----|
| `exact` | exact number | `SELECT count(*) …` |
| `capped` | exact up to 10,000; above that `10000` and `"total_capped": true` | `SELECT count(*) FROM (SELECT 1 … LIMIT 10001) s` |
| `none` | `null` | no count query |

UIs over large objects (kanban columns, infinite lists) use `capped` and show
"10,000+". Assistant read tools use `capped`.

Unknown field or unsupported operator for the field type ⇒ `400` with
`code = "validation.query"`.

### List response

```json
{
  "items": [
    {
      "id": "0193a7c2-…",
      "number": "PZ-2026-1182",
      "supplier_id": "0193a7b0-…",
      "status": "received",
      "notes": null,
      "active": true,
      "created_at": "2026-11-28T08:12:44Z",
      "updated_at": "2026-11-28T09:01:02Z",
      "created_by": "0193…",
      "updated_by": "0193…",
      "source_system": "erp-main",
      "source_id": "88123",
      "etag": "\"1764317462000000\""
    }
  ],
  "total": 1,
  "limit": 50,
  "offset": 0
}
```

`tenant_id` is never returned.

## Create / update

- `POST` body: object fields only. System fields in the body ⇒ `400`.
  Missing `required` field ⇒ `422` `validation.failed` with `errors`.
- `PATCH` body: subset of writable fields. `readonly` fields ⇒ `422`.
- Response: the full record (`201` for create, `200` for update).
- `DELETE` ⇒ `204`, sets `active = false`.

## Optimistic concurrency (ETag)

- `GET …/{id}`, `POST`, and `PATCH` responses carry
  `ETag: "<updated_at as microseconds since epoch>"` (strong ETag).
- Every record in JSON (single and list items) also carries the same value
  in field `etag`, so list-based UIs (kanban, tables) can send `If-Match`
  without refetching the record.
- `PATCH` and `DELETE` accept `If-Match: "<etag>"`. The kernel adds
  `AND updated_at = <etag time>` to the `UPDATE`; zero rows affected while
  the row still exists ⇒ `412 precondition.failed` with the current ETag in
  the response header.
- `If-Match` is optional for REST clients; **the SPA always sends it** on
  edit forms, and built-in update handlers accept an optional `etag` in the
  action input (`builtin:update` input `{ id, patch, etag? }`).
- Without `If-Match` the update is last-write-wins.

## Mutations and idempotency

All `POST`, `PATCH`, `DELETE`, and action calls accept header
`Idempotency-Key: <1..128 chars>`. Same key + same body within 24 h ⇒ the
stored response is replayed (header `Idempotent-Replayed: true`). Same key +
different body ⇒ `409` `idempotency.conflict`. MCP calls always get a
kernel-generated key. Details: [22-audit-outbox-idempotency.md](./22-audit-outbox-idempotency.md).

## Status codes

| Code | When |
|------|------|
| 200 / 201 / 204 | success |
| 400 | malformed JSON, bad query parameter |
| 401 | no/expired credentials (`auth.unauthenticated`, `auth.session_expired`) |
| 403 | authenticated but not allowed (`rbac.forbidden`) |
| 404 | unknown object type, or record not visible (never reveal existence) |
| 409 | idempotency conflict, confirmation required, unique violation |
| 412 | `If-Match` does not match (`precondition.failed`) |
| 413 | upload larger than `ORB_FILES_MAX_BYTES` |
| 415 | unsupported document format (`knowledge.unsupported_format`) |
| 422 | validation of fields / action input |
| 429 | rate limit (`Retry-After` header) |
| 503 | kernel worker or connector unavailable |

Error body format: [29-errors-observability.md](./29-errors-observability.md).

## OpenAPI generation

- Static kernel routes: each handler has `#[utoipa::path]`; `router.rs`
  registers them with `utoipa-axum` `routes!()` so the Axum path and the
  spec path are the same string. Adding a kernel endpoint is: annotate the
  handler, then `.routes(routes!(crate::…::handler))`.
- Dynamic part: at request time, for every object in the registry, add the
  five object paths with request/response schemas derived from the model TOML
  (in addition to the generic `/api/v2/objects/{module}/{object}` templates).
- Each module action is added as `POST /api/v2/actions/{action_id}` with
  extension `x-orbiteus-action: true`.
- Served at `/api/v2/openapi.json`; Swagger `/api/v2/docs`; ReDoc `/api/v2/redoc`.
  The SPA generates types from the JSON
  ([28-frontend-conventions.md](./28-frontend-conventions.md)).
- `info.title` = instance `name` ([40](./40-white-label.md)); `info.version`
  = kernel version. Do not hardcode `Orbiteus` as the API title.
