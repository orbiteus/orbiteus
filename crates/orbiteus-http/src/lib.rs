//! Axum HTTP surface for `orbiteusd`.

#![forbid(unsafe_code)]
#![recursion_limit = "256"]

mod actions;
mod admin;
mod agents;
mod attachments;
mod auth;
mod branding;
pub mod error;
mod health;
mod idempotency;
mod knowledge;
mod mcp;
mod metrics;
mod oauth;
mod oidc;
mod objects;
mod openapi;
mod password_reset;
mod portal;
mod rate_layer;
mod realtime;
mod request_id;
pub mod router;
pub mod state;
mod status;
mod webhooks;

pub use agents::execute_run as execute_agent_run;
pub use error::ApiError;
pub use router::router;
pub use state::{AppState, connect_redis};
pub use webhooks::deliver as deliver_webhook;
pub use webhooks::sign as webhook_sign;
