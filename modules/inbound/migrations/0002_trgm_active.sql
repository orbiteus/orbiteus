CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE INDEX IF NOT EXISTS m_inbound_supplier_active_idx
  ON m_inbound_supplier (tenant_id, created_at DESC) WHERE active;
CREATE INDEX IF NOT EXISTS m_inbound_supplier_name_trgm
  ON m_inbound_supplier USING gin (name gin_trgm_ops);

CREATE INDEX IF NOT EXISTS m_inbound_delivery_active_idx
  ON m_inbound_delivery (tenant_id, created_at DESC) WHERE active;
CREATE INDEX IF NOT EXISTS m_inbound_delivery_number_trgm
  ON m_inbound_delivery USING gin (number gin_trgm_ops);

CREATE INDEX IF NOT EXISTS m_inbound_shortage_active_idx
  ON m_inbound_shortage (tenant_id, created_at DESC) WHERE active;
CREATE INDEX IF NOT EXISTS m_inbound_shortage_sku_trgm
  ON m_inbound_shortage USING gin (sku gin_trgm_ops);
