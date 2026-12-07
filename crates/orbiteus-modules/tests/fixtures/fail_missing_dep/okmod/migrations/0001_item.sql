CREATE TABLE m_okmod_item (
  id                uuid PRIMARY KEY,
  tenant_id         uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at        timestamptz NOT NULL DEFAULT now(),
  updated_at        timestamptz NOT NULL DEFAULT now(),
  created_by        uuid,
  updated_by        uuid,
  active            boolean NOT NULL DEFAULT true,
  source_system     text,
  source_id         text,
  source_synced_at  timestamptz,
  number            text NOT NULL,
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_okmod_item (tenant_id, created_at DESC);
