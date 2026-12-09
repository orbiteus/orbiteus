# 38 — Parity features: engine and data (F1–F8, F13, F16, F17, F21)

Specifications required by [ADR-0031](./adr/0031-full-parity-with-1x.md).
Product and AI features (F9–F12, F14, F15, F18–F20) are in
[39-parity-features-product.md](./39-parity-features-product.md).

Kernel migration numbers for this file: `0005_parity_engine.sql` (tables below).

---

## F1 — Model-first migrations (`orbiteusd make-migration`)

The model TOML is the single definition of an object. The developer never
writes the object table by hand.

```bash
orbiteusd make-migration crm --name add_lead_source
# writes modules/crm/migrations/0004_add_lead_source.sql
```

Algorithm:

1. Load the module's model TOMLs and read the current database catalog
   (`information_schema.columns`, `pg_indexes`) for its `m_<module>_*` tables.
2. For each object without a table: `CREATE TABLE` with all system columns
   ([17](./17-data-model.md)), declared fields with mapped types,
   `NOT NULL` for `required`, `CHECK` for `enum`, `REFERENCES` for `ref`,
   `UNIQUE (tenant_id, col)` for `unique`, and the standard indexes:
   - `(tenant_id, created_at DESC) WHERE active`
   - one index per `ref` column
   - `GIN (col gin_trgm_ops)` per `searchable` column (adds
     `CREATE EXTENSION IF NOT EXISTS pg_trgm` once)
   - `(tenant_id, <field>, updated_at DESC) WHERE active` per field listed in
     the model's `index_for_grouping = ["stage_id"]`
3. For each existing table: `ALTER TABLE … ADD COLUMN` for new fields (new
   `required` field needs a `default` in TOML, else the command fails with
   an explanation), new indexes for new `ref` / `searchable` fields.
4. **Never** drops or alters existing columns. Removed fields and type
   changes are printed as warnings with a suggested manual SQL statement.
5. Writes the next free `NNNN_<name>.sql`; prints "no changes" and writes
   nothing when the database matches.

The generated file is committed and may be edited (extra indexes). It is a
normal migration from then on (checksum-protected). `orbiteusd check` still
verifies that tables match models.

Model TOML key added: `index_for_grouping = [ … ]` (optional).

---

## F2 — Reference label expansion (`expand`)

`GET /api/v2/objects/crm/lead?expand=stage_id,owner_id`

- For each listed `ref` field, the response item gains `<field>__title` =
  the target record's `title_field` value.
- Fields that point at users use `type = "ref"`, `ref = "kernel.user"`
  (column `REFERENCES kernel_users(id)`); title = user `name`. Any
  authenticated user may see names of users in their own tenant.
- One batched query per expanded field (`WHERE id = ANY($ids)`), with the
  target object's `row_filter(read)`: a target the caller cannot read gives
  `null`, never an error.
- Works on list, get, `builtin:search`, `builtin:get`, and the MCP read tools
  (`expand` argument). Max 5 fields per request.

---

## F3 — Aggregates

`GET /api/v2/objects/{module}/{object}/aggregate`

| Parameter | Rule |
|-----------|------|
| `op` | `count` \| `sum` \| `avg` \| `min` \| `max` (required) |
| `field` | required unless `op=count`; must be `int` or `decimal` (`min`/`max` also `date`, `datetime`) |
| `group_by` | optional, up to 2 comma-separated fields; date/datetime fields accept a bucket suffix `:day` `:week` `:month` `:quarter` `:year` |
| filters | same filter parameters as the list endpoint, incl. `q` |
| `expand` | labels for `ref` group keys |
| `limit` | max groups, default 100, max 1,000; ordered by value DESC |

Response:

```json
{
  "op": "sum", "field": "value",
  "groups": [
    { "key": { "stage_id": "0193…" }, "key_titles": { "stage_id": "Negotiation" }, "value": "1250000.0000", "count": 412 },
    { "key": { "stage_id": "0193…" }, "key_titles": { "stage_id": "Offer" }, "value": "830000.0000", "count": 977 }
  ],
  "total_groups": 5
}
```

- Permission `<object>:read`; the read `row_filter` applies (same rows as the list).
- `decimal` results as strings; `count` always included.
- MCP tool `orbiteus__aggregate_objects { object, op, field?, group_by?, filter?, limit? }`
  (respects `ai_visible`).
- SQL is built with identifiers from the registry only; date buckets use
  `date_trunc('<unit>', col AT TIME ZONE <user timezone>)`.

---

## F4 — Sequences (document numbers)

Model TOML field option:

```toml
[[field]]
name = "number"
type = "string"
sequence = "LEAD-{YYYY}-{seq:6}"   # LEAD-2026-000123
```

- Tokens: `{YYYY}`, `{YY}`, `{MM}`, `{seq:N}` (zero-padded, N 1–12).
  The counter resets per period when the pattern contains `{YYYY}`/`{YY}`
  (yearly) or `{MM}` (monthly); otherwise never.
- The field becomes server-assigned: omitted on create ⇒ kernel fills it;
  provided on create ⇒ `422` (unless the caller is the connector sync, which
  keeps source numbers). Never writable via PATCH.
- Allocation inside the create transaction (no gaps on rollback):

```sql
CREATE TABLE kernel_sequences (
  tenant_id   uuid NOT NULL REFERENCES kernel_tenants(id),
  object      text NOT NULL,
  field       text NOT NULL,
  period_key  text NOT NULL,      -- '2026', '2026-11', or ''
  next_value  bigint NOT NULL,
  PRIMARY KEY (tenant_id, object, field, period_key)
);
-- INSERT … ON CONFLICT DO UPDATE SET next_value = kernel_sequences.next_value + 1 RETURNING next_value - 1
```

- Admin view: `GET /api/v2/admin/sequences` (current counters, read-only).

---

## F5 — Seeds and demo data

`modules/<name>/seed/<object>.toml`:

```toml
[[record]]
key = "new"                    # stable id within this object
name = "New"
sequence = 10

[[record]]
key = "won"
name = "Won"
sequence = 50
is_final = true
```

- Refs to other seeded records: `stage_id = { seed = "crm.stage:new" }`.
- Stored with `source_system = 'seed'`, `source_id = <key>`. **Insert only**:
  an existing row (active or soft-deleted) is never modified or recreated,
  so user edits and deletions survive upgrades.
- Applied for a tenant: on `orbiteusd create-tenant`, when a module is
  enabled for the tenant (F13), and at `orbiteusd serve` start for missing
  keys. Order: modules in dependency order, files in name order (put
  referenced objects first: `10_stage.toml`, `20_lead.toml`).
- Audit: one `module.seeded` row per module and tenant with counts.
- Demo data: `modules/<name>/seed/demo/*.toml`, same format, applied only by
  `orbiteusd seed --demo --tenant <slug>`. Never in production unless run
  explicitly.

---

## F6 — Scheduled actions

`actions.toml`:

```toml
[[schedule]]
id       = "inbound.daily_shortage_report"
action   = "inbound.email_shortage_report"
cron     = "0 7 * * 1-5"          # 5-field cron
timezone = "Europe/Warsaw"
enabled  = true                   # default per tenant
input    = { date = "$today", to = ["warehouse@example.com"] }
```

- Input variables: `$today`, `$yesterday` (dates in the schedule timezone),
  `$now`.
- Runs per tenant where the module is enabled, as the **tenant system
  principal** (`actor = system`, full rights inside the tenant, audited).
- Per-tenant overrides in `kernel_schedules`:

```sql
CREATE TABLE kernel_schedules (
  tenant_id    uuid NOT NULL REFERENCES kernel_tenants(id),
  schedule_id  text NOT NULL,
  enabled      boolean NOT NULL,
  cron         text,                -- null = module default
  input        jsonb,               -- null = module default
  last_run_at  timestamptz,
  next_run_at  timestamptz,
  last_status  text,                -- 'succeeded' | 'failed' | 'skipped'
  last_run_id  uuid,                -- kernel_action_runs.id
  PRIMARY KEY (tenant_id, schedule_id)
);
```

- Scheduler loop in `orbiteusd serve` every 30 s: due schedules
  (`next_run_at <= now()`), lock `SET orb:lock:sched:<tenant>:<id>:<slot> NX PX 3600000`
  (one run per slot across replicas), invoke the action (normal pipeline,
  `confirm` is skipped for schedules), compute `next_run_at` with `croner`.
- Missed slots during downtime: run **once** on startup, not once per slot.
- Admin: `GET /api/v2/admin/schedules`, `PATCH /api/v2/admin/schedules/{id}`
  (`enabled`, `cron`, `input`), `POST /api/v2/admin/schedules/{id}/run` (now).
- Agent schedules are part of F10 (agents have their own `schedule_cron`).

---

## F7 — Outbound webhooks

```sql
CREATE TABLE kernel_webhooks (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  name             text NOT NULL,
  url              text NOT NULL,             -- https only in production
  events           text[] NOT NULL,           -- e.g. {'crm.lead.created','crm.lead.updated','action.completed'}
  fields           text[],                    -- update events: fire only if one of these changed
  secret_enc       bytea NOT NULL,            -- HMAC secret (AES-GCM)
  auth_header_name text,
  auth_value_enc   bytea,
  emit_on_sync     boolean NOT NULL DEFAULT false,
  enabled          boolean NOT NULL DEFAULT true,
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, name)
);
```

- Events: `<module>.<object>.created|updated|deleted`, `action.completed`,
  `action.failed`. Wildcard `<module>.<object>.*` and `*` allowed.
- After a mutation commits, matching webhooks get an outbox row
  `webhook.deliver` (same transaction as the mutation). Connector sync emits
  only to webhooks with `emit_on_sync = true`.
- Delivery: `POST url`, body:

```json
{ "id": "<delivery uuid>", "event": "crm.lead.updated", "occurred_at": "2026-11-29T15:01:02Z",
  "tenant": "acme", "object": "crm.lead", "record_id": "0193…",
  "data": { …record JSON, sensitive fields omitted… }, "changed": ["stage_id"] }
```

- Headers: `X-Orbiteus-Event`, `X-Orbiteus-Delivery`, `X-Orbiteus-Timestamp`,
  `X-Orbiteus-Signature: sha256=<hex HMAC-SHA256(secret, timestamp + "." + body)>`,
  optional custom auth header. Timeout 10 s. 2xx = delivered; other =
  outbox retry policy ([22](./22-audit-outbox-idempotency.md)).
- Admin: `GET/POST /api/v2/admin/webhooks`, `GET/PATCH/DELETE /…/{id}`,
  `POST /…/{id}/test` (synthetic event, returns status code and latency),
  `GET /…/{id}/deliveries` (last 100 outbox rows for this webhook).

---

## F8 — Record attachments

Files attached to any record (separate from knowledge documents; not
indexed unless converted).

```sql
CREATE TABLE kernel_attachments (
  id          uuid PRIMARY KEY,
  tenant_id   uuid NOT NULL REFERENCES kernel_tenants(id),
  object      text NOT NULL,
  record_id   uuid NOT NULL,
  file_id     uuid NOT NULL REFERENCES kernel_files(id),
  name        text NOT NULL,
  mime_type   text NOT NULL,
  size_bytes  bigint NOT NULL,
  source      text NOT NULL DEFAULT 'user' CHECK (source IN ('user','portal','system')),
  created_by  uuid,
  created_at  timestamptz NOT NULL DEFAULT now(),
  active      boolean NOT NULL DEFAULT true
);
CREATE INDEX kernel_attachments_record_idx ON kernel_attachments (tenant_id, object, record_id) WHERE active;
```

| Method | Path | Permission |
|--------|------|-----------|
| GET | `/api/v2/objects/{module}/{object}/{id}/attachments` | record visible under `read` |
| POST | `/api/v2/objects/{module}/{object}/{id}/attachments` (multipart `file`) | record visible under `update` |
| GET | `/api/v2/attachments/{id}/download` | record visible under `read` |
| DELETE | `/api/v2/attachments/{id}` (soft) | record visible under `update` |
| POST | `/api/v2/attachments/{id}/to-knowledge` `{ collection_id }` | `knowledge.document:create` — creates a document reusing the same `file_id` |
| GET | `/api/v2/admin/attachments` | admin list with filters (`object`, `from`, `to`) |

Any MIME type; files served with `Content-Disposition: attachment` and
`X-Content-Type-Options: nosniff`. Size limit `ORB_FILES_MAX_BYTES`. Audit
`attachment.added` / `attachment.removed`.

---

## F13 — Per-tenant module enablement

- `ORB_MODULES_ENABLED` = modules **installed** on the instance (migrations
  run, registry loaded).
- Per tenant:

```sql
CREATE TABLE kernel_tenant_modules (
  tenant_id   uuid NOT NULL REFERENCES kernel_tenants(id),
  module      text NOT NULL,
  enabled     boolean NOT NULL,
  changed_at  timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (tenant_id, module)
);
```

  No row ⇒ enabled. Core modules (`base`, `knowledge`) cannot be disabled.
- Disabled for a tenant ⇒ its objects, actions, MCP tools, schedules,
  webhook events, and sync mappings are invisible for that tenant
  (`404 object.unknown` / `action.not_found`). Data is kept.
- Cannot disable a module while an enabled module depends on it (`409`).
- Enabling applies missing seeds (F5).
- Admin: `GET /api/v2/admin/modules` (installed modules, version, enabled,
  dependencies), `PUT /api/v2/admin/modules/{name}` `{ "enabled": false }`
  (superadmin only). Takes effect immediately on all replicas (Redis
  `PUBLISH orb:modules:invalidate <tenant>`).

---

## F16 — AI exposure per object (`ai_visible`)

Model TOML key `ai_visible` (default `true`). `false` ⇒ the object is
excluded from `orbiteus__list_objects`, `search_objects`, `get_object`,
`aggregate_objects`, `semantic_search_objects`, and agent tools — even for
users who can read it in the SPA. Actions on that object are exposed only if
the module declares them explicitly. Use for HR, salaries, personal data.

---

## F17 — Semantic search over records (`embed_fields`)

Model TOML key: `embed_fields = ["notes", "description"]` (`string`/`text`
fields).

- Requires an embeddings provider ([35](./35-knowledge-layer.md)); without one
  the key is ignored (full-text `q=` still works).
- On create/update that changes an embedded field, the kernel enqueues
  outbox `knowledge.embed_record { object, record_id }`: concatenate the
  fields (`field label: value` lines), chunk with the knowledge chunker,
  embed, replace the record's chunks.
- Chunks live in `kernel_doc_chunks` (generalized by `object` + `record_id`,
  see [35](./35-knowledge-layer.md)). Soft delete removes them.
- `POST /api/v2/objects/{module}/{object}/semantic-search` `{ query, limit ≤ 25 }`
  ⇒ records (with `score` and the matching passage) filtered by the object's
  `row_filter(read)`.
- MCP / agent tool `orbiteus__semantic_search_objects { object, query, limit ≤ 10 }`.
- Connector sync writes do enqueue embedding for changed rows, batched (one
  outbox row per sync page, not per record).

---

## F21 — Core module `base` (companies and partners)

Shipped in `modules/base/` (core, always enabled), like 1.x `modules/base`:

| Object | Purpose | Key fields |
|--------|---------|------------|
| `base.company` | Legal entities of the tenant | `name`, `tax_id`, `country`, `currency`, `follow_up`, `follow_up_note` |
| `base.partner` | Organisations and people the company works with (customers, suppliers) | `name`, `kind` (`organization`/`person`), `email`, `phone`, `tax_id`, `parent_id` (ref partner), `tags` (json) |

Roles: `base.reader` (read both), `base.editor` (read/create/update/delete).
Actions (`modules/base/actions.toml`): `base.search_companies`,
`base.get_company`, `base.search_partners`, `base.get_partner`,
`base.flag_company` (confirm), `base.note_company` (confirm).
Other modules `ref` these objects (e.g. `inbound.supplier` may become
`base.partner` in deployments that prefer one partner list).
`kernel_users` gains nothing; user-to-company assignment is on the user
form (1.x many2many). **Screen** `/admin/companies` is in the 1.x core
ship set ([43](./43-core-ship-set.md)). `base.partner` is optional extra,
not on the 1.x dashboard.

---

## Kernel tables added by this file

`kernel_sequences`, `kernel_schedules`, `kernel_webhooks`,
`kernel_attachments`, `kernel_tenant_modules` — all in
`crates/orbiteus-store/migrations/0005_parity_engine.sql`.
