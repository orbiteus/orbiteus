//! Connector failures.

/// Source or kernel error.
#[derive(Debug, thiserror::Error)]
pub enum ConnectorError {
    /// 401/403 at source.
    #[error("unauthorized at source")]
    Unauthorized,
    /// 404 at source.
    #[error("not found at source")]
    NotFound,
    /// 429.
    #[error("rate limited by source")]
    RateLimited {
        /// Optional sleep.
        retry_after_secs: Option<u64>,
    },
    /// Bad input or config.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Other source HTTP/JSON.
    #[error("source error: {0}")]
    Source(String),
    /// Deadline.
    #[error("timeout")]
    Timeout,
    /// Kernel persistence / crypto.
    #[error("{0}")]
    Internal(String),
}

impl ConnectorError {
    /// Outbox should retry.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            Self::RateLimited { .. } | Self::Source(_) | Self::Timeout
        )
    }
}
