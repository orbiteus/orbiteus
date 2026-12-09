//! Files, chunking, embeddings, search (T27).

#![forbid(unsafe_code)]

mod chunk;
mod embed;
mod error;
mod extract;
mod files;
mod ingest;
mod search;

pub use chunk::{chunk, normalize, token_estimate};
pub use embed::{configured, embed_texts};
pub use error::KnowledgeError;
pub use extract::{extract, resolve_mime};
pub use files::{FileRef, LocalFileStore, ensure_root};
pub use ingest::{IngestResult, embed_record, enqueue_ingest, fail_doc, ingest};
pub use search::{SearchHit, SearchOut, search, search_records, stale_chunk_count};
