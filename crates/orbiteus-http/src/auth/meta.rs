//! Per-request IP / UA / request-id without consuming the body.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use std::convert::Infallible;

use super::ratelimit::client_ip;
use crate::state::AppState;

/// Login metadata from headers + peer.
pub(crate) struct LoginMeta {
    /// Client IP (trusted XFF or peer).
    pub ip: String,
    /// User-Agent.
    pub user_agent: Option<String>,
    /// Correlation id.
    pub request_id: String,
}

impl FromRequestParts<AppState> for LoginMeta {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self {
            ip: client_ip(parts, &state.cfg.trusted_proxies),
            user_agent: parts
                .headers
                .get(axum::http::header::USER_AGENT)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string),
            request_id: parts
                .headers
                .get("x-request-id")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("unknown")
                .to_string(),
        })
    }
}
