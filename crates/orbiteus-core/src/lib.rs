//! Kernel primitives: config, ids, principal, time, RFC 9457 problems.

#![forbid(unsafe_code)]

pub mod config;
mod envparse;
pub mod error;
pub mod identity;
pub mod ids;
pub mod principal;
pub mod problem;
pub mod realtime;
pub mod time;

pub use config::{Config, OidcConfig, RateLimits, RuntimeEnv};
pub use error::ConfigError;
pub use identity::AppIdentity;
pub use ids::new_id;
pub use principal::{Actor, AuthMethod, Principal};
pub use problem::{FieldError, Problem};
