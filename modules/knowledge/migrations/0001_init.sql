CREATE TABLE m_knowledge_collection (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  name text NOT NULL,
  description text,
  visibility text NOT NULL DEFAULT 'all' CHECK (visibility IN ('all','roles')),
  allowed_roles jsonb NOT NULL DEFAULT '[]'::jsonb,
  UNIQUE (tenant_id, source_system, source_id),
  UNIQUE (tenant_id, name)
);
CREATE INDEX ON m_knowledge_collection (tenant_id, created_at DESC);

CREATE TABLE m_knowledge_document (
  id uuid PRIMARY KEY,
  tenant_id uuid NOT NULL REFERENCES kernel_tenants(id),
  created_at timestamptz NOT NULL DEFAULT now(),
  updated_at timestamptz NOT NULL DEFAULT now(),
  created_by uuid, updated_by uuid,
  active boolean NOT NULL DEFAULT true,
  source_system text, source_id text, source_synced_at timestamptz,
  collection_id uuid NOT NULL REFERENCES m_knowledge_collection(id),
  title text NOT NULL,
  source_type text NOT NULL DEFAULT 'inline' CHECK (source_type IN ('upload','inline','connector')),
  content_text text,
  file_id uuid,
  mime_type text,
  size_bytes bigint,
  content_sha256 text,
  status text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','processing','ready','failed')),
  error text,
  chunk_count integer NOT NULL DEFAULT 0,
  indexed_at timestamptz,
  related_object text,
  related_id uuid,
  visibility text NOT NULL DEFAULT 'all' CHECK (visibility IN ('all','roles')),
  allowed_roles jsonb NOT NULL DEFAULT '[]'::jsonb,
  UNIQUE (tenant_id, source_system, source_id)
);
CREATE INDEX ON m_knowledge_document (tenant_id, created_at DESC);
CREATE INDEX ON m_knowledge_document (collection_id);
