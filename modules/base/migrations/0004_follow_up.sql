ALTER TABLE m_base_company ADD COLUMN IF NOT EXISTS follow_up boolean NOT NULL DEFAULT false;
ALTER TABLE m_base_company ADD COLUMN IF NOT EXISTS follow_up_note text;
CREATE INDEX IF NOT EXISTS m_base_company_follow_up_idx
  ON m_base_company (tenant_id) WHERE follow_up AND active;
