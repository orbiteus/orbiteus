//! Axum HTTP surface for `orbiteusd`.

#![forbid(unsafe_code)]
#![recursion_limit = "256"]

mod actions;
mod admin;
mod agent_loop;
mod agent_tools;
mod agents;
mod llm;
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
mod objects;
mod oidc;
mod openapi;
mod password_reset;
mod portal;
mod rate_layer;
mod realtime;
mod request_id;
pub mod router;
pub mod spa;
pub mod state;
mod status;
mod webhooks;

pub use agent_loop::{execute_run as execute_agent_run, AgentLoopEnv};
pub use error::ApiError;
pub use router::router;
pub use state::{AppState, connect_redis};
pub use webhooks::deliver as deliver_webhook;
pub use webhooks::sign as webhook_sign;
