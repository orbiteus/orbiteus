//! Auth crate errors (mapped to problem+json in HTTP).

use thiserror::Error;

/// Password / JWT / session failure.
#[derive(Debug, Error)]
pub enum AuthError {
    /// Hash or verify failed internally.
    #[error("password hasher: {0}")]
    Hasher(String),
    /// Blocking pool closed.
    #[error("spawn_blocking join")]
    Join,
    /// JWT encode/decode.
    #[error("jwt: {0}")]
    Jwt(String),
    /// Session row missing or expired.
    #[error("session expired")]
    SessionExpired,
    /// Database.
    #[error(transparent)]
    Store(#[from] orbiteus_store::StoreError),
    /// sqlx.
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
}

impl From<tokio::task::JoinError> for AuthError {
    fn from(_: tokio::task::JoinError) -> Self {
        Self::Join
    }
}
