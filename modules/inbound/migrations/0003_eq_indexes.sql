CREATE INDEX IF NOT EXISTS m_inbound_supplier_name_eq ON m_inbound_supplier (tenant_id, name);
CREATE INDEX IF NOT EXISTS m_inbound_supplier_email_eq ON m_inbound_supplier (tenant_id, email);
CREATE INDEX IF NOT EXISTS m_inbound_shortage_sku_eq ON m_inbound_shortage (tenant_id, sku);
