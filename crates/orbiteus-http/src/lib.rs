//! Axum HTTP surface for `orbiteusd`.

#![forbid(unsafe_code)]

mod admin;
mod auth;
pub mod error;
mod health;
mod idempotency;
mod metrics;
mod objects;
mod openapi;
pub mod router;
pub mod state;
mod status;

pub use error::ApiError;
pub use router::router;
pub use state::{AppState, connect_redis};
