CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE INDEX IF NOT EXISTS m_base_partner_name_trgm ON m_base_partner USING gin (name gin_trgm_ops);
CREATE INDEX IF NOT EXISTS m_base_partner_name_eq ON m_base_partner (tenant_id, name);
CREATE INDEX IF NOT EXISTS m_base_partner_email_eq ON m_base_partner (tenant_id, email);
CREATE INDEX IF NOT EXISTS m_base_partner_phone_eq ON m_base_partner (tenant_id, phone);
CREATE INDEX IF NOT EXISTS m_base_partner_tax_id_eq ON m_base_partner (tenant_id, tax_id);

CREATE INDEX IF NOT EXISTS m_base_company_name_eq ON m_base_company (tenant_id, name);
CREATE INDEX IF NOT EXISTS m_base_company_tax_id_eq ON m_base_company (tenant_id, tax_id);
