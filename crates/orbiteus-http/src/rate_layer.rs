//! IP / user / tenant buckets on every request (chapter 23).

use std::task::{Context, Poll};

use axum::extract::Request;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::cookie::CookieJar;
use futures::future::BoxFuture;
use orbiteus_auth::jwt::decode_access;
use orbiteus_auth::refresh_hash;
use tower::{Layer, Service};
use uuid::Uuid;

use crate::auth::ratelimit::{client_ip_from_headers, hit};
use crate::state::AppState;

/// Cloned `AppState` rate limiter.
#[derive(Clone)]
pub struct RateLimitLayer {
    /// Kernel state.
    pub state: AppState,
}

impl<S> Layer<S> for RateLimitLayer {
    type Service = RateLimitService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RateLimitService {
            inner,
            state: self.state.clone(),
        }
    }
}

/// Service wrapper.
#[derive(Clone)]
pub struct RateLimitService<S> {
    inner: S,
    state: AppState,
}

impl<S> Service<Request> for RateLimitService<S>
where
    S: Service<Request, Response = Response> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    type Response = Response;
    type Error = S::Error;
    type Future = BoxFuture<'static, Result<Self::Response, Self::Error>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request) -> Self::Future {
        let inner = self.inner.clone();
        let mut inner = std::mem::replace(&mut self.inner, inner);
        let state = self.state.clone();
        let path = req.uri().path().to_string();
        let headers = req.headers().clone();
        let ip =
            client_ip_from_headers(req.headers(), req.extensions(), &state.cfg.trusted_proxies);
        Box::pin(async move {
            if let Err(e) = enforce(&state, &path, &headers, &ip).await {
                return Ok(e.into_response());
            }
            inner.call(req).await
        })
    }
}

async fn enforce(
    state: &AppState,
    path: &str,
    headers: &axum::http::HeaderMap,
    ip: &str,
) -> Result<(), crate::error::ApiError> {
    if path.starts_with("/health") || path == "/metrics" {
        return Ok(());
    }
    if let Some((uid, tid, mcp)) = peek_ids(state, path, headers).await {
        hit(state, "user", &uid, 600, 60).await?;
        hit(state, "tenant", &tid, 6000, 60).await?;
        if mcp {
            hit(state, "mcp_user", &uid, 120, 60).await?;
        }
        return Ok(());
    }
    hit(state, "ip", ip, 120, 60).await
}

async fn peek_ids(
    state: &AppState,
    path: &str,
    headers: &axum::http::HeaderMap,
) -> Option<(String, String, bool)> {
    let mcp = path.starts_with("/mcp");
    if let Some(raw) = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        && raw.len() > 7
        && raw[..7].eq_ignore_ascii_case("Bearer ")
    {
        let token = raw[7..].trim();
        if token.starts_with("orb_pat_") {
            return pat_ids(state, token).await.map(|(u, t)| (u, t, mcp));
        }
        if let Ok(c) = decode_access(&state.cfg, token) {
            return Some((c.sub.to_string(), c.tid.to_string(), mcp));
        }
        return None;
    }
    let jar = CookieJar::from_headers(headers);
    let c = jar.get("orb_at")?;
    let claims = decode_access(&state.cfg, c.value()).ok()?;
    Some((claims.sub.to_string(), claims.tid.to_string(), mcp))
}

/// Lookup only; does not touch `last_used_at` (auth extractor owns that).
async fn pat_ids(state: &AppState, token: &str) -> Option<(String, String)> {
    let hash = refresh_hash(token);
    let row: Option<(Uuid, Uuid)> = sqlx::query_as(
        r#"
        SELECT user_id, tenant_id
        FROM kernel_api_tokens
        WHERE token_hash = $1
          AND revoked_at IS NULL
          AND (expires_at IS NULL OR expires_at > now())
        "#,
    )
    .bind(&hash)
    .fetch_optional(&state.sqlx)
    .await
    .ok()?;
    let (user_id, tenant_id) = row?;
    Some((user_id.to_string(), tenant_id.to_string()))
}
