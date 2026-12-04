//! Crate-level errors for configuration and parsing.

use thiserror::Error;

/// Failure loading kernel configuration or identity.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// A required `ORB_*` variable was unset or empty.
    #[error("missing required environment variable {0}")]
    MissingVar(&'static str),
    /// Variable present but not a valid value for its type.
    #[error("invalid value for {name}: {reason}")]
    InvalidValue {
        /// Environment variable name.
        name: &'static str,
        /// Why the value was rejected.
        reason: String,
    },
    /// `ORB_SECRETS_KEY` (or previous) did not decode to 32 bytes.
    #[error("{name} must decode from base64 to exactly 32 bytes, got {got}")]
    SecretsKeyLength {
        /// Environment variable name.
        name: &'static str,
        /// Decoded length.
        got: usize,
    },
    /// `ORB_JWT_SECRET` decoded to fewer than 32 bytes.
    #[error("{name} must decode from base64 to at least 32 bytes, got {got}")]
    JwtSecretLength {
        /// Environment variable name.
        name: &'static str,
        /// Decoded length.
        got: usize,
    },
    /// Production (or any env) has no `app.toml` and no `ORB_APP_NAME`.
    #[error(
        "application identity missing: run `orbiteusd init` or set ORB_APP_NAME (looked for {path})"
    )]
    MissingIdentity {
        /// Path that was read (from `ORB_APP_TOML`).
        path: String,
    },
    /// `app.toml` existed but could not be parsed.
    #[error("failed to read application identity {path}: {source}")]
    IdentityIo {
        /// Path of `app.toml`.
        path: String,
        /// Underlying IO error.
        #[source]
        source: std::io::Error,
    },
    /// TOML syntax or schema error in `app.toml`.
    #[error("invalid application identity {path}: {reason}")]
    IdentityParse {
        /// Path of `app.toml`.
        path: String,
        /// Parse reason.
        reason: String,
    },
}
