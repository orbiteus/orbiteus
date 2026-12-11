CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS btree_gin;
CREATE INDEX IF NOT EXISTS m_base_company_name_trgm
  ON m_base_company USING gin (name gin_trgm_ops);
CREATE INDEX IF NOT EXISTS m_base_company_tenant_name_trgm
  ON m_base_company USING gin (tenant_id, name gin_trgm_ops);
CREATE INDEX IF NOT EXISTS m_base_company_follow_up_note_trgm
  ON m_base_company USING gin (follow_up_note gin_trgm_ops);
