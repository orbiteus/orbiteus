CREATE EXTENSION IF NOT EXISTS vector;

CREATE TABLE kernel_files (
  id             uuid PRIMARY KEY,
  tenant_id      uuid NOT NULL REFERENCES kernel_tenants(id),
  sha256         text NOT NULL,
  size_bytes     bigint NOT NULL,
  mime_type      text NOT NULL,
  original_name  text NOT NULL,
  storage_path   text NOT NULL,
  created_by     uuid,
  created_at     timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, sha256)
);

CREATE TABLE kernel_doc_chunks (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  object           text NOT NULL,
  record_id        uuid NOT NULL,
  ordinal          integer NOT NULL,
  content          text NOT NULL,
  token_estimate   integer NOT NULL,
  embedding        vector(1024),
  embedding_model  text,
  content_tsv      tsvector GENERATED ALWAYS AS (to_tsvector('simple', content)) STORED,
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (object, record_id, ordinal)
);
CREATE INDEX kernel_doc_chunks_rec_idx  ON kernel_doc_chunks (tenant_id, object, record_id);
CREATE INDEX kernel_doc_chunks_tsv_idx  ON kernel_doc_chunks USING gin (content_tsv);
CREATE INDEX kernel_doc_chunks_hnsw_idx ON kernel_doc_chunks USING hnsw (embedding vector_cosine_ops);
