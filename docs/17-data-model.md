# 17 — Data model

Object CRUD uses **SeaORM 2** (ADR-0034). Migrations are SeaORM-generated
SQL from model TOML (`orbiteusd make-migration`). Bulk sync may use sqlx.

Two kinds of tables:

1. **Kernel tables** `kernel_*` — owned by `crates/orbiteus-store/migrations/`.
2. **Object tables** `m_<module>_<object>` — owned by `modules/<name>/migrations/`.

## Migration runner

- Sources, applied in order: kernel first, then modules in dependency
  order (`depends_on` in `module.toml`, topological, ties by name).
- File name: `NNNN_snake_name.sql` (4 digits, starts at `0001`).
- Each file runs in **one transaction**. Whole run holds
  `pg_advisory_lock(728311)`.
- Applied files are recorded; a changed checksum of an applied file aborts
  with an error (never edit an applied migration — add a new one).
- Within a source, **every** unapplied file is applied in ascending
  version order, even if a higher version was applied earlier (tasks may
  land out of order). Version numbers are never reused.
- No down migrations in 2.0.0. Fix forward.
- Only **enabled** modules' migrations run ([36-operations-runbook.md](./36-operations-runbook.md#enabling-and-disabling-modules)).
- Command: `orbiteusd migrate`. `orbiteusd serve` refuses to start if
  migrations are pending.

### Reserved kernel migration numbers

| File | Task | Content |
|------|------|---------|
| `0001_kernel.sql` | T02 | Tables below |
| `0002_oauth.sql` | T18 | OAuth clients, codes, grants ([25-mcp-server.md](./25-mcp-server.md)) |
| `0003_knowledge.sql` | T27 | `kernel_files`, `kernel_doc_chunks` ([35-knowledge-layer.md](./35-knowledge-layer.md)) |
| `0004_oidc.sql` | T28 | `kernel_user_identities` ([20-auth-sessions.md](./20-auth-sessions.md)) |
| `0005_parity_engine.sql` | T31–T35 | sequences, schedules, webhooks, attachments, tenant modules ([38](./38-parity-features.md)) |
| `0006_parity_product.sql` | T36–T38 | AI credentials, agents, agent runs, share links, comments, password resets; audit actor `portal` ([39](./39-parity-features-product.md)) |
| `0007_intelligence.sql` | T42–T49 | Agent visibility, evals, credential egress |
| `0008_user_companies.sql` | workplace | `kernel_user_companies` (user ↔ `base.company`) |

Module object tables are **generated** from model TOML by
`orbiteusd make-migration` ([38 F1](./38-parity-features.md#f1--model-first-migrations-orbiteusd-make-migration));
hand-written module SQL is only for extras (custom indexes, extensions).

```sql
CREATE TABLE IF NOT EXISTS kernel_schema_migrations (
  source      text        NOT NULL,          -- 'kernel' or module name
  version     integer     NOT NULL,          -- NNNN
  name        text        NOT NULL,
  checksum    text        NOT NULL,          -- sha256 hex of file bytes
  applied_at  timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (source, version)
);
```

## Kernel tables — `0001_kernel.sql`

```sql
CREATE TABLE kernel_tenants (
  id          uuid PRIMARY KEY,
  slug        text NOT NULL UNIQUE CHECK (slug ~ '^[a-z0-9][a-z0-9-]{1,62}$'),
  name        text NOT NULL,
  active      boolean NOT NULL DEFAULT true,
  created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE kernel_users (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  email            text NOT NULL,
  name             text NOT NULL,
  password_hash    text NOT NULL,
  is_superadmin    boolean NOT NULL DEFAULT false,
  active           boolean NOT NULL DEFAULT true,
  language         text NOT NULL DEFAULT 'en',
  timezone         text NOT NULL DEFAULT 'UTC',
  totp_secret_enc  bytea,
  totp_enabled     boolean NOT NULL DEFAULT false,
  last_login_at    timestamptz,
  created_at       timestamptz NOT NULL DEFAULT now(),
  updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX kernel_users_email_uq ON kernel_users (lower(email));
CREATE INDEX kernel_users_tenant_idx ON kernel_users (tenant_id);

CREATE TABLE kernel_user_roles (
  tenant_id  uuid NOT NULL REFERENCES kernel_tenants(id),
  user_id    uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  role_code  text NOT NULL,                 -- validated against access.toml roles
  PRIMARY KEY (tenant_id, user_id, role_code)
);

CREATE TABLE kernel_sessions (
  id            uuid PRIMARY KEY,
  family_id     uuid NOT NULL,              -- same for all rotations of one login
  tenant_id     uuid NOT NULL REFERENCES kernel_tenants(id),
  user_id       uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  refresh_hash  text NOT NULL UNIQUE,       -- sha256 hex
  created_at    timestamptz NOT NULL DEFAULT now(),
  expires_at    timestamptz NOT NULL,
  rotated_at    timestamptz,                -- set when replaced by a newer row
  revoked_at    timestamptz,
  ip            inet,
  user_agent    text
);
CREATE INDEX kernel_sessions_user_idx ON kernel_sessions (user_id);
CREATE INDEX kernel_sessions_family_idx ON kernel_sessions (family_id);

CREATE TABLE kernel_recovery_codes (
  id         uuid PRIMARY KEY,
  user_id    uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  code_hash  text NOT NULL,
  used_at    timestamptz
);

CREATE TABLE kernel_api_tokens (
  id            uuid PRIMARY KEY,
  tenant_id     uuid NOT NULL REFERENCES kernel_tenants(id),
  user_id       uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  name          text NOT NULL,
  prefix        text NOT NULL,              -- first 12 chars, shown in UI
  token_hash    text NOT NULL UNIQUE,       -- sha256 hex of full token
  created_at    timestamptz NOT NULL DEFAULT now(),
  expires_at    timestamptz,
  last_used_at  timestamptz,
  revoked_at    timestamptz
);

CREATE TABLE kernel_audit_log (
  id           uuid PRIMARY KEY,
  tenant_id    uuid,
  actor        text NOT NULL CHECK (actor IN ('user','ai','system')),   -- 0006 adds 'portal'
  user_id      uuid,
  request_id   text NOT NULL,
  object       text,                        -- 'inbound.delivery' or 'kernel.user'
  record_id    uuid,
  operation    text NOT NULL,               -- see 22-audit-outbox-idempotency.md
  action_id    text,
  outcome      text NOT NULL DEFAULT 'ok' CHECK (outcome IN ('ok','denied','error')),
  diff         jsonb,
  metadata     jsonb NOT NULL DEFAULT '{}',
  created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX kernel_audit_record_idx ON kernel_audit_log (tenant_id, object, record_id, created_at DESC);
CREATE INDEX kernel_audit_user_idx   ON kernel_audit_log (tenant_id, user_id, created_at DESC);
CREATE INDEX kernel_audit_op_idx     ON kernel_audit_log (tenant_id, actor, operation, created_at DESC);

CREATE TABLE kernel_outbox (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL,
  kind             text NOT NULL,           -- 'mail.send' | 'connector.call' | 'knowledge.ingest'
  payload          jsonb NOT NULL,
  status           text NOT NULL DEFAULT 'pending'
                   CHECK (status IN ('pending','running','done','dead')),
  attempts         integer NOT NULL DEFAULT 0,
  next_attempt_at  timestamptz NOT NULL DEFAULT now(),
  last_error       text,
  action_run_id    uuid,
  created_at       timestamptz NOT NULL DEFAULT now(),
  updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX kernel_outbox_due_idx ON kernel_outbox (next_attempt_at) WHERE status = 'pending';

CREATE TABLE kernel_idempotency (
  tenant_id        uuid NOT NULL,
  user_id          uuid NOT NULL,
  key              text NOT NULL,
  request_hash     text NOT NULL,           -- sha256(method + path + body)
  response_status  integer,
  response_body    jsonb,
  created_at       timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (tenant_id, user_id, key)
);

CREATE TABLE kernel_action_runs (
  id                  uuid PRIMARY KEY,
  tenant_id           uuid NOT NULL,
  action_id           text NOT NULL,
  user_id             uuid NOT NULL,
  actor               text NOT NULL CHECK (actor IN ('user','ai','system')),
  status              text NOT NULL CHECK (status IN
                      ('awaiting_confirmation','running','succeeded','failed','queued')),
  input               jsonb NOT NULL,
  output              jsonb,
  error               jsonb,
  confirm_token_hash  text,
  confirm_expires_at  timestamptz,
  request_id          text NOT NULL,
  created_at          timestamptz NOT NULL DEFAULT now(),
  finished_at         timestamptz
);
CREATE INDEX kernel_action_runs_tenant_idx ON kernel_action_runs (tenant_id, created_at DESC);

CREATE TABLE kernel_connector_instances (
  id                  uuid PRIMARY KEY,
  tenant_id           uuid NOT NULL REFERENCES kernel_tenants(id),
  connector_type      text NOT NULL,        -- e.g. 'http_json'
  name                text NOT NULL,
  config              jsonb NOT NULL DEFAULT '{}',   -- non-secret
  secret_enc          bytea,                -- AES-GCM of JSON secrets
  enabled             boolean NOT NULL DEFAULT true,
  sync_interval_secs  integer,              -- null = no scheduled sync
  last_sync_at        timestamptz,
  last_error          text,
  created_at          timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, name)
);

CREATE TABLE kernel_sync_cursors (
  connector_instance_id  uuid NOT NULL REFERENCES kernel_connector_instances(id) ON DELETE CASCADE,
  object                 text NOT NULL,
  cursor                 text,
  updated_at             timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (connector_instance_id, object)
);

CREATE TABLE kernel_settings (
  tenant_id  uuid NOT NULL REFERENCES kernel_tenants(id),
  key        text NOT NULL,
  value      jsonb NOT NULL,
  PRIMARY KEY (tenant_id, key)
);
```

## Object tables

Every object table **must** contain these system columns, in this form:

```sql
CREATE TABLE m_<module>_<object> (
  id                uuid PRIMARY KEY,
  tenant_id         uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now(),
  created_by        uuid,
  updated_by        uuid,
  active            boolean NOT NULL DEFAULT true,
  source_system     text,          -- connector instance name, null = native
  source_id         text,          -- id in the source system
  source_synced_at  timestamptz,
  -- business columns from model/<object>.toml follow
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_<module>_<object> (tenant_id, created_at DESC);
```

## Field type mapping

The model TOML type decides the column type, the JSON shape, and validation.
`orbiteusd check` fails when a column type does not match.

| TOML `type` | Postgres | JSON | Notes |
|-------------|----------|------|-------|
| `string` | `text` | string | `max_length` enforced in kernel |
| `text` | `text` | string | long text, not searchable by default |
| `int` | `bigint` | number | |
| `decimal` | `numeric(18,4)` | **string** | `"12.5000"` |
| `bool` | `boolean` | boolean | |
| `date` | `date` | string `YYYY-MM-DD` | |
| `datetime` | `timestamptz` | string RFC 3339 | |
| `uuid` | `uuid` | string | |
| `enum` | `text` + `CHECK (col IN (...))` | string | `values = [...]` |
| `json` | `jsonb` | any | |
| `ref` | `uuid` + `REFERENCES m_<target>(id)` | string | `ref = "<module>.<object>"` |

`required = true` ⇒ `NOT NULL`. `unique = true` ⇒ `UNIQUE (tenant_id, <col>)`.

## Rules

- Tenant FK is mandatory on every object table.
- Cross-module `ref` is allowed only if the target module is in `depends_on`.
- No triggers in module migrations (kernel owns `updated_at`, audit).
- Indexes for every `ref` column and every field used in record rules.
- Extensions allowed in module migrations: `pg_trgm`, `btree_gin`
  (`CREATE EXTENSION IF NOT EXISTS …`). Nothing else.

## Indexing for large objects (≥ 1 million rows)

| Access pattern | Index |
|----------------|-------|
| Default list (`-created_at`) | `(tenant_id, created_at DESC) WHERE active` |
| Kanban / grouped lists | `(tenant_id, <group field>, updated_at DESC) WHERE active` |
| Record rule on owner | `(tenant_id, <owner field>, <group field>, updated_at DESC) WHERE active` |
| `q=` search on `searchable` fields | `GIN (<col> gin_trgm_ops)` and `GIN (tenant_id, <col> gin_trgm_ops)` (`pg_trgm` + `btree_gin`) |
| Sync upsert | the mandatory `UNIQUE (tenant_id, source_system, source_id)` |

Partitioning is **not** used in 2.0.0: a single table with these indexes
handles tens of millions of rows. Revisit above ~100 million rows per object.
