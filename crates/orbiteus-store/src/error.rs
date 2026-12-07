//! Store and migration errors.

use thiserror::Error;

/// Persistence or migration failure.
#[derive(Debug, Error)]
pub enum StoreError {
    /// sqlx driver error.
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    /// SeaORM connection/query error.
    #[error(transparent)]
    SeaOrm(#[from] sea_orm::DbErr),
    /// Filesystem error while reading a migration.
    #[error("migration file {path}: {source}")]
    Io {
        /// Path of the SQL file.
        path: String,
        /// Underlying IO error.
        #[source]
        source: std::io::Error,
    },
    /// Applied migration file bytes no longer match the recorded checksum.
    #[error(
        "checksum mismatch for {mig_source}/{version:04} ({name}): recorded {recorded}, file {actual}"
    )]
    ChecksumMismatch {
        /// `kernel` or module name.
        mig_source: String,
        /// Numeric version NNNN.
        version: i32,
        /// File stem name.
        name: String,
        /// sha256 hex stored in `kernel_schema_migrations`.
        recorded: String,
        /// sha256 hex of bytes on disk.
        actual: String,
    },
    /// Migration file name is not `NNNN_snake_name.sql`.
    #[error("invalid migration file name {path}")]
    InvalidFileName {
        /// Path that failed to parse.
        path: String,
    },
}

/// sqlx transaction used by audit/outbox/idempotency.
pub type PgTransaction<'a> = sqlx::Transaction<'a, sqlx::Postgres>;
