CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS btree_gin;
CREATE INDEX IF NOT EXISTS m_knowledge_collection_name_trgm
  ON m_knowledge_collection USING gin (name gin_trgm_ops);
CREATE INDEX IF NOT EXISTS m_knowledge_document_title_trgm
  ON m_knowledge_document USING gin (title gin_trgm_ops);
CREATE INDEX IF NOT EXISTS m_knowledge_document_tenant_title_trgm
  ON m_knowledge_document USING gin (tenant_id, title gin_trgm_ops);
