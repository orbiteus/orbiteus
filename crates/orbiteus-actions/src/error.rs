//! Action pipeline errors.

use orbiteus_core::FieldError;

/// Invoke failure.
#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    /// Unknown action id.
    #[error("action not found")]
    NotFound,
    /// `requires` not granted.
    #[error("forbidden")]
    Forbidden,
    /// Input schema.
    #[error("validation failed")]
    Validation(Vec<FieldError>),
    /// Two-step confirm.
    #[error("confirmation required")]
    ConfirmationRequired {
        /// Run waiting for confirm.
        run_id: uuid::Uuid,
        /// Plain token (once).
        confirm_token: String,
        /// Dialog text.
        summary: String,
    },
    /// Wrong input or reused/expired token.
    #[error("confirmation mismatch")]
    ConfirmationMismatch,
    /// Stale etag on builtin update.
    #[error("precondition failed")]
    Precondition {
        /// Current etag.
        etag: String,
    },
    /// Handler timeout.
    #[error("action timeout")]
    Timeout,
    /// Unique on create.
    #[error("unique")]
    Unique,
    /// Get/update missed the row.
    #[error("object not found")]
    ObjectNotFound,
    /// Handler path is not compiled into this binary (`module:` or connector).
    #[error("unsupported handler: {0}")]
    Unsupported(&'static str),
    /// Bug.
    #[error("{0}")]
    Internal(String),
    /// Module business code (`inbound.no_shortages`).
    #[error("{code}")]
    Domain {
        /// Stable code.
        code: String,
        /// Human detail.
        message: String,
    },
}
