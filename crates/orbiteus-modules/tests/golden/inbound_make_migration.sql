CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE TABLE m_inbound_supplier (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  name text NOT NULL,
  email text,
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_inbound_supplier (tenant_id, created_at DESC) WHERE active;
CREATE INDEX ON m_inbound_supplier USING gin (name gin_trgm_ops);
CREATE INDEX ON m_inbound_supplier (tenant_id, name);
CREATE INDEX ON m_inbound_supplier (tenant_id, email);

CREATE TABLE m_inbound_delivery (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  number text NOT NULL,
  supplier_id uuid NOT NULL REFERENCES m_inbound_supplier(id),
  received_on date,
  status text DEFAULT 'expected' CHECK (status IN ('expected','received','closed')),
  UNIQUE (tenant_id, source_system, source_id),
  UNIQUE (tenant_id, number)
);
CREATE INDEX ON m_inbound_delivery (tenant_id, created_at DESC) WHERE active;
CREATE INDEX ON m_inbound_delivery USING gin (number gin_trgm_ops);
CREATE INDEX ON m_inbound_delivery (supplier_id);

CREATE TABLE m_inbound_shortage (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  delivery_id uuid NOT NULL REFERENCES m_inbound_delivery(id),
  supplier_id uuid NOT NULL REFERENCES m_inbound_supplier(id),
  received_on date NOT NULL,
  sku text NOT NULL,
  expected_qty numeric(18,4) NOT NULL,
  missing_qty numeric(18,4) NOT NULL,
  return_status text DEFAULT 'none' CHECK (return_status IN ('none','proposed','created')),
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_inbound_shortage (tenant_id, created_at DESC) WHERE active;
CREATE INDEX ON m_inbound_shortage (delivery_id);
CREATE INDEX ON m_inbound_shortage (supplier_id);
CREATE INDEX ON m_inbound_shortage USING gin (sku gin_trgm_ops);
CREATE INDEX ON m_inbound_shortage (tenant_id, sku);

