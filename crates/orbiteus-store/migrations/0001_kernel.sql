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
