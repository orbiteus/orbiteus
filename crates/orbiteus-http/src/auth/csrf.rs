//! CSRF for cookie-authenticated mutations (D23).

use axum::extract::Request;
use axum::http::{Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::cookie::CookieJar;
use orbiteus_auth::constant_eq;

use crate::error::ApiError;

/// Skip login (no session), safe methods, and Bearer.
pub async fn csrf_middleware(req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let method = req.method().clone();
    if path == "/api/v2/auth/login"
        || path == "/api/v2/auth/password/forgot"
        || path == "/api/v2/auth/password/reset"
        || path == "/api/v2/portal/exchange"
        || path == "/oauth/token"
        || path == "/oauth/register"
        || is_safe(&method)
    {
        return next.run(req).await;
    }
    let refresh = path == "/api/v2/auth/refresh";
    if bearer_present(req.headers()) && !refresh {
        return next.run(req).await;
    }
    let jar = CookieJar::from_headers(req.headers());
    if !refresh && jar.get("orb_at").is_none() {
        return next.run(req).await;
    }
    let cookie = jar.get("orb_csrf").map(|c| c.value()).unwrap_or("");
    let header = req
        .headers()
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if cookie.is_empty() || !constant_eq(cookie, header) {
        return ApiError::Csrf.into_response();
    }
    next.run(req).await
}

fn is_safe(method: &Method) -> bool {
    matches!(method, &Method::GET | &Method::HEAD | &Method::OPTIONS)
}

fn bearer_present(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.len() > 7 && v[..7].eq_ignore_ascii_case("Bearer "))
}
