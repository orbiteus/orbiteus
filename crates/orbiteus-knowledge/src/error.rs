//! Knowledge layer errors.

use thiserror::Error;

/// Ingest / search failure.
#[derive(Debug, Error)]
pub enum KnowledgeError {
    /// 415 at upload.
    #[error("unsupported format")]
    UnsupportedFormat,
    /// Empty after extract.
    #[error("knowledge.empty")]
    Empty,
    /// More than 2000 chunks.
    #[error("knowledge.too_large")]
    TooLarge,
    /// Embedding vector length ≠ 1024.
    #[error("knowledge.embedding_dimension")]
    EmbeddingDimension,
    /// Provider down (retryable).
    #[error("knowledge.embedding_unavailable: {0}")]
    EmbeddingUnavailable(String),
    /// Extractor failure (non-retryable).
    #[error("extract: {0}")]
    Extract(String),
    /// IO / store.
    #[error("{0}")]
    Internal(String),
}

impl KnowledgeError {
    /// Outbox should retry.
    pub fn retryable(&self) -> bool {
        matches!(self, Self::EmbeddingUnavailable(_))
    }

    /// Stable document.error code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnsupportedFormat => "knowledge.unsupported_format",
            Self::Empty => "knowledge.empty",
            Self::TooLarge => "knowledge.too_large",
            Self::EmbeddingDimension => "knowledge.embedding_dimension",
            Self::EmbeddingUnavailable(_) => "knowledge.embedding_unavailable",
            Self::Extract(_) | Self::Internal(_) => "knowledge.failed",
        }
    }
}
