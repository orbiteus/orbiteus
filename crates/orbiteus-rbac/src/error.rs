//! RBAC errors.

/// Compile or cache failure.
#[derive(Debug, thiserror::Error)]
pub enum RbacError {
    /// Unknown filter operator after parse (should not happen post T08).
    #[error("unknown filter op `{0}`")]
    Op(String),
    /// Database.
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    /// Redis publish.
    #[error(transparent)]
    Redis(#[from] redis::RedisError),
}
