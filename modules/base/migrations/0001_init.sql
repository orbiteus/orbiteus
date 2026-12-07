CREATE TABLE m_base_company (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  name text NOT NULL,
  tax_id text,
  country text,
  currency text DEFAULT 'PLN',
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_base_company (tenant_id, created_at DESC) WHERE active;

CREATE TABLE m_base_partner (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  name text NOT NULL,
  kind text NOT NULL DEFAULT 'organization' CHECK (kind IN ('organization','person')),
  email text,
  phone text,
  tax_id text,
  parent_id uuid REFERENCES m_base_partner(id),
  tags jsonb,
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_base_partner (tenant_id, created_at DESC) WHERE active;
CREATE INDEX ON m_base_partner (parent_id);
