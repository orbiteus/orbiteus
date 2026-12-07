CREATE TABLE kernel_sequences (
  tenant_id   uuid NOT NULL REFERENCES kernel_tenants(id),
  object      text NOT NULL,
  field       text NOT NULL,
  period_key  text NOT NULL,
  next_value  bigint NOT NULL,
  PRIMARY KEY (tenant_id, object, field, period_key)
);

CREATE TABLE kernel_schedules (
  tenant_id    uuid NOT NULL REFERENCES kernel_tenants(id),
  schedule_id  text NOT NULL,
  enabled      boolean NOT NULL,
  cron         text,
  input        jsonb,
  last_run_at  timestamptz,
  next_run_at  timestamptz,
  last_status  text,
  last_run_id  uuid,
  PRIMARY KEY (tenant_id, schedule_id)
);

CREATE TABLE kernel_webhooks (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  name             text NOT NULL,
  url              text NOT NULL,
  events           text[] NOT NULL,
  fields           text[],
  secret_enc       bytea NOT NULL,
  auth_header_name text,
  auth_value_enc   bytea,
  emit_on_sync     boolean NOT NULL DEFAULT false,
  enabled          boolean NOT NULL DEFAULT true,
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, name)
);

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

CREATE TABLE kernel_tenant_modules (
  tenant_id   uuid NOT NULL REFERENCES kernel_tenants(id),
  module      text NOT NULL,
  enabled     boolean NOT NULL,
  changed_at  timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (tenant_id, module)
);
