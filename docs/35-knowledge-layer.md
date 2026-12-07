# 35 — Knowledge layer

Documents the company's AI must work with — procedures, contracts, specs,
price lists — stored, chunked, embedded, and searchable **under RBAC**.
Implemented in Rust in crate `orbiteus-knowledge` (task T27). No Python on
this path.

## Building blocks

| Piece | Where | Notes |
|-------|-------|-------|
| Core module `knowledge` | `modules/knowledge/` (shipped in repo, enabled by default) | Objects `knowledge.collection`, `knowledge.document`; roles |
| Files | `kernel_files` + local volume `ORB_FILES_PATH` | Original uploads, content-addressed |
| Chunks | `kernel_doc_chunks` | Text + embedding + full-text vector |
| Ingestion | outbox kind `knowledge.ingest` | Extract → chunk → embed → store |
| Search | `POST /api/v2/knowledge/search`, MCP `orbiteus__search_knowledge` | Vector when embeddings are configured, else full-text |

## Module `knowledge`

`modules/knowledge/module.toml`

```toml
name = "knowledge"
version = "2.0.0"
title = "Knowledge"
description = "Company documents searchable by people and assistants."
depends_on = []
```

`modules/knowledge/model/collection.toml`

```toml
object = "collection"
label = "Collection"
description = "Group of documents with shared visibility."
title_field = "name"

[[field]]
name = "name"
type = "string"
required = true
unique = true
max_length = 200
searchable = true

[[field]]
name = "description"
type = "text"

[[field]]
name = "visibility"
type = "enum"
values = ["all", "roles"]
default = "all"
description = "all = every knowledge reader; roles = only users with one of allowed_roles"

[[field]]
name = "allowed_roles"
type = "json"
default = []
description = "Role codes, used when visibility = roles"
```

`modules/knowledge/model/document.toml`

```toml
object = "document"
label = "Document"
description = "A company document. Its text is chunked for semantic search."
title_field = "title"

[[field]]
name = "collection_id"
type = "ref"
ref = "knowledge.collection"
required = true

[[field]]
name = "title"
type = "string"
required = true
max_length = 300
searchable = true

[[field]]
name = "source_type"
type = "enum"
values = ["upload", "inline", "connector"]
default = "inline"
readonly = true

[[field]]
name = "content_text"
type = "text"
description = "Inline text (source_type = inline or connector). Empty for uploads."

[[field]]
name = "file_id"
type = "uuid"
readonly = true

[[field]]
name = "mime_type"
type = "string"
max_length = 100
readonly = true

[[field]]
name = "size_bytes"
type = "int"
readonly = true

[[field]]
name = "content_sha256"
type = "string"
max_length = 64
readonly = true

[[field]]
name = "status"
type = "enum"
values = ["pending", "processing", "ready", "failed"]
default = "pending"
readonly = true

[[field]]
name = "error"
type = "string"
max_length = 500
readonly = true

[[field]]
name = "chunk_count"
type = "int"
default = 0
readonly = true

[[field]]
name = "indexed_at"
type = "datetime"
readonly = true

[[field]]
name = "related_object"
type = "string"
max_length = 120
description = "Optional link to a canonical object type, e.g. inbound.supplier"

[[field]]
name = "related_id"
type = "uuid"

# Copied from the collection by the kernel; used by record rules.
[[field]]
name = "visibility"
type = "enum"
values = ["all", "roles"]
default = "all"
readonly = true

[[field]]
name = "allowed_roles"
type = "json"
default = []
readonly = true
```

The kernel copies `visibility` and `allowed_roles` from the collection to its
documents on document create, and to all documents of a collection when the
collection changes (same transaction). That keeps record rules single-table.

`modules/knowledge/security/access.toml`

```toml
[[role]]
code = "knowledge.reader"
title = "Knowledge reader"

[[role]]
code = "knowledge.editor"
title = "Knowledge editor"

[[grant]]
role = "knowledge.reader"
object = "knowledge.collection"
ops = ["read"]

[[grant]]
role = "knowledge.reader"
object = "knowledge.document"
ops = ["read"]

[[grant]]
role = "knowledge.editor"
object = "knowledge.collection"
ops = ["read", "create", "update", "delete"]

[[grant]]
role = "knowledge.editor"
object = "knowledge.document"
ops = ["read", "create", "update", "delete"]

# Readers see public collections and collections shared with one of their roles.
[[rule]]
role = "knowledge.reader"
object = "knowledge.collection"
ops = ["read"]
filter = [{ field = "visibility", op = "eq", value = "all" }]

[[rule]]
role = "knowledge.reader"
object = "knowledge.collection"
ops = ["read"]
filter = [{ field = "allowed_roles", op = "overlaps", value = "$user_roles" }]

[[rule]]
role = "knowledge.reader"
object = "knowledge.document"
ops = ["read"]
filter = [{ field = "visibility", op = "eq", value = "all" }]

[[rule]]
role = "knowledge.reader"
object = "knowledge.document"
ops = ["read"]
filter = [{ field = "allowed_roles", op = "overlaps", value = "$user_roles" }]
```

Editors have no rules — they see everything in the tenant. The `overlaps`
operator and `$user_roles` variable are defined in
[21-rbac-engine.md](./21-rbac-engine.md).

## Kernel tables — `crates/orbiteus-store/migrations/0003_knowledge.sql`

```sql
CREATE EXTENSION IF NOT EXISTS vector;

CREATE TABLE kernel_files (
  id             uuid PRIMARY KEY,
  tenant_id      uuid NOT NULL REFERENCES kernel_tenants(id),
  sha256         text NOT NULL,
  size_bytes     bigint NOT NULL,
  mime_type      text NOT NULL,
  original_name  text NOT NULL,
  storage_path   text NOT NULL,          -- relative to ORB_FILES_PATH
  created_by     uuid,
  created_at     timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, sha256)
);

CREATE TABLE kernel_doc_chunks (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  object           text NOT NULL,        -- 'knowledge.document' or any object with embed_fields (38 F17)
  record_id        uuid NOT NULL,        -- id in m_<object> (no FK: kernel migrations run first)
  ordinal          integer NOT NULL,
  content          text NOT NULL,
  token_estimate   integer NOT NULL,
  embedding        vector(1024),         -- null when no embeddings provider
  embedding_model  text,
  content_tsv      tsvector GENERATED ALWAYS AS (to_tsvector('simple', content)) STORED,
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (object, record_id, ordinal)
);
CREATE INDEX kernel_doc_chunks_rec_idx  ON kernel_doc_chunks (tenant_id, object, record_id);
CREATE INDEX kernel_doc_chunks_tsv_idx  ON kernel_doc_chunks USING gin (content_tsv);
CREATE INDEX kernel_doc_chunks_hnsw_idx ON kernel_doc_chunks USING hnsw (embedding vector_cosine_ops);
```

The kernel deletes chunk rows when a document is soft-deleted or re-indexed.

## File storage

- Trait `FileStore { put(stream) -> FileRef, open(ref) -> stream }`; 2.0.0
  ships `LocalFileStore` (S3 is out of v2.0.0 scope).
- Path: `{ORB_FILES_PATH}/{tenant_id}/{sha256[0..2]}/{sha256}`.
- Upload streams to a temp file in the same directory while computing
  SHA-256, enforces `ORB_FILES_MAX_BYTES`, then renames atomically. Same
  hash in the same tenant ⇒ reuse the existing `kernel_files` row.
- Files are never deleted in 2.0.0 (soft-deleted documents keep their file
  for audit). Backups must include the volume ([36-operations-runbook.md](./36-operations-runbook.md)).

## Supported formats (2.0.0)

| MIME type | Extraction |
|-----------|-----------|
| `text/plain`, `text/markdown`, `text/csv` | UTF-8 (invalid bytes replaced) |
| `application/json` | UTF-8 pretty-printed |
| `text/html` | `html2text` (width 120) |
| `application/pdf` | `pdf-extract` (text layer only, no OCR) |

MIME type comes from the upload `Content-Type` part header; if it is
`application/octet-stream`, the file extension decides (`.txt .md .csv .json
.html .htm .pdf`). Anything else ⇒ `415 knowledge.unsupported_format` at
upload time. DOCX/XLSX/PPTX and OCR are out of v2.0.0 scope.

## Ingestion pipeline

```mermaid
sequenceDiagram
    actor U as User (SPA) or connector sync
    participant K as orbiteusd
    participant FS as File volume
    participant DB as Postgres
    participant OB as Outbox drain
    participant EP as Embeddings provider

    U->>K: upload file / inline text
    K->>FS: stream + sha256
    K->>DB: document status=pending + outbox knowledge.ingest (one tx)
    K-->>U: 201 document
    OB->>DB: claim job (SKIP LOCKED)
    OB->>FS: read file
    OB->>OB: extract → normalize → chunk
    OB->>EP: POST /embeddings (batches of 64)
    EP-->>OB: vectors[1024]
    OB->>DB: replace chunks + status=ready + audit (one tx)
    OB-->>U: SSE record:knowledge.document:<id>
```

Trigger: document created or its content changed (new upload, `content_text`
changed, connector sync with a different `content_sha256`), or explicit
reindex. The kernel sets `status = pending` and enqueues outbox
`knowledge.ingest { document_id }` in the same transaction.

```
handler knowledge.ingest:
  1  load document (tenant-scoped); if inactive ⇒ done
  2  status = processing
  3  text = extract(file) or content_text
     normalize: CRLF→LF, collapse >2 blank lines, trim
     empty ⇒ failed "knowledge.empty" (no retry)
  4  chunks = chunk(text)                        # rules below
     > 2000 chunks ⇒ failed "knowledge.too_large" (no retry)
  5  if embeddings configured:
        vectors = embed(chunks, batch = 64)      # retryable on provider error
        each vector length must be 1024 ⇒ else failed "knowledge.embedding_dimension"
  6  BEGIN
       DELETE FROM kernel_doc_chunks WHERE object = 'knowledge.document' AND record_id = …
       INSERT chunks (+ embedding, embedding_model)
       UPDATE document SET status='ready', chunk_count, indexed_at=now(), error=null
       audit operation 'knowledge.indexed' (metadata: chunk_count, mode)
     COMMIT
  7  publish realtime record:knowledge.document:<id>
on non-retryable error: status='failed', error=<code>, outbox row done
on retryable error after the last outbox attempt: status='failed', error='knowledge.embedding_unavailable'
```

### Chunking rules (deterministic)

1. Split text into paragraphs on blank lines.
2. Append paragraphs to the current chunk while its length ≤ **1,600**
   characters.
3. A paragraph longer than 1,600 characters is split at the last sentence end
   (`. ! ?` followed by space) or, failing that, the last space before 1,600.
4. Each chunk after the first starts with the last **200** characters of the
   previous chunk (overlap), cut at a word boundary.
5. `token_estimate = ceil(chars / 4)`.

## Embeddings provider

OpenAI-compatible `POST {ORB_EMBEDDINGS_URL}/embeddings` (works with OpenAI,
Azure OpenAI-compatible gateways, Ollama `/v1`, vLLM, LiteLLM).

```json
{ "model": "text-embedding-3-small", "input": ["chunk 1", "chunk 2"], "dimensions": 1024 }
```

- `dimensions` is sent only when `ORB_EMBEDDINGS_SEND_DIMENSIONS=true`
  (OpenAI `text-embedding-3-*`). Otherwise the model must natively output
  1024 dimensions (e.g. `bge-m3`, `mxbai-embed-large`).
- Header `Authorization: Bearer {ORB_EMBEDDINGS_API_KEY}` when set.
- Timeout 60 s per batch. HTTP 429/5xx/timeout ⇒ retryable.
- `ORB_EMBEDDINGS_URL` empty ⇒ no vectors; search uses full-text mode.
- Changing `ORB_EMBEDDINGS_MODEL` makes existing vectors stale: search uses
  only chunks whose `embedding_model` equals the current model, and
  `/api/v2/system/status` reports `knowledge.stale_chunks`. Run
  `orbiteusd knowledge reindex --all`.

## Search

`POST /api/v2/knowledge/search`

```json
{ "query": "return policy for damaged pallets", "collection_id": null, "limit": 8 }
```

Permission: `knowledge.document:read`. `limit` default 8, max 25. Query
1–1,000 characters.

```json
{
  "mode": "vector",
  "results": [
    { "chunk_id": "…", "document_id": "…", "document_title": "Supplier returns procedure",
      "collection_id": "…", "ordinal": 3, "score": 0.83,
      "content": "Damaged pallets must be photographed before…" }
  ]
}
```

Vector mode SQL (inside one transaction):

```sql
SET LOCAL hnsw.iterative_scan = relaxed_order;
SELECT c.id, c.record_id AS document_id, c.ordinal, c.content, d.title, d.collection_id,
       1 - (c.embedding <=> $1) AS score
FROM kernel_doc_chunks c
JOIN m_knowledge_document d ON d.id = c.record_id AND c.object = 'knowledge.document'
WHERE c.tenant_id = $2 AND d.tenant_id = $2
  AND d.active AND d.status = 'ready'
  AND c.embedding_model = $3
  AND ( <row_filter(principal, knowledge.document, read)> )
  [AND d.collection_id = $4]
ORDER BY c.embedding <=> $1
LIMIT $5;
```

Full-text mode: same joins and filters, `c.content_tsv @@ plainto_tsquery('simple', $1)`,
ordered by `ts_rank(c.content_tsv, plainto_tsquery('simple', $1)) DESC`;
`score` = rank.

The query text itself is embedded with the same provider (one call). Search
is audited only as a metric (`orb_knowledge_searches_total`), not per call —
it is a read.

## Other endpoints

| Method | Path | Permission | Behaviour |
|--------|------|-----------|-----------|
| POST | `/api/v2/knowledge/documents/upload` | `knowledge.document:create` | multipart: `file`, `collection_id`, optional `title` (default file name), `related_object`, `related_id` ⇒ `201` document (`status = pending`) |
| GET | `/api/v2/knowledge/documents/{id}/file` | `knowledge.document:read` (row visible) | streams original file with `Content-Disposition: attachment` |
| POST | `/api/v2/knowledge/documents/{id}/reindex` | `knowledge.document:update` | `202`, enqueues ingest |

Inline documents use the generic `POST /api/v2/objects/knowledge/document`
with `content_text`; the kernel sets `source_type = inline` and enqueues
ingestion.

Connector sync can target `knowledge.document` (map remote text to
`content_text`, set `collection_id` via `refs` or a fixed `defaults.collection_id`
in the mapping). Re-ingestion happens only when `content_sha256` changes.

## MCP tool

| Tool | Input | Present when |
|------|-------|--------------|
| `orbiteus__search_knowledge` | `{ query, collection_id?, limit? }` (limit ≤ 10 over MCP) | user can read `knowledge.document` |

Description given to the assistant: *"Search company documents the user may
read. Returns text passages with document titles. Cite document_title in
answers."* Result: compact JSON of `results`.

## Limits

| Limit | Value | Setting |
|-------|-------|---------|
| Max upload size | 25 MiB | `ORB_FILES_MAX_BYTES` |
| Max chunks per document | 2,000 | constant |
| Embedding batch | 64 inputs | constant |
| Search limit | 25 REST / 10 MCP | constant |
| Concurrent ingest jobs per replica | 2 | `ORB_KNOWLEDGE_CONCURRENCY` |

## Required tests

1. Chunker: fixed input text ⇒ exact expected chunk boundaries and overlaps.
2. Upload txt/pdf/html ⇒ document `ready` with chunks; `.docx` ⇒ 415.
3. Full-text search works with `ORB_EMBEDDINGS_URL` empty.
4. Vector search against a mock embeddings server (deterministic vectors).
5. Reader without the collection's role does not get its chunks; collection
   change of `allowed_roles` updates document visibility.
6. Model change ⇒ stale chunks excluded; reindex restores results.
7. Provider 500 ⇒ outbox retry; after max attempts ⇒ document `failed`.
8. MCP `orbiteus__search_knowledge` respects the same RBAC.
