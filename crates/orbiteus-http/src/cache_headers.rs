//! HTTP cache policy (docs/23 T51). Authenticated JSON is never stored.

use axum::extract::Request;
use axum::http::{HeaderValue, Method, header};
use axum::middleware::Next;
use axum::response::Response;

const NO_STORE: HeaderValue = HeaderValue::from_static("no-store");
const NO_CACHE: HeaderValue = HeaderValue::from_static("no-cache");
const BRANDING_TTL: HeaderValue = HeaderValue::from_static("public, max-age=60");

/// Attach `Cache-Control` after the inner handler.
pub async fn attach(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_owned();
    let method = req.method().clone();
    let mut res = next.run(req).await;
    if method == Method::GET && is_public_branding(&path) {
        res.headers_mut()
            .insert(header::CACHE_CONTROL, BRANDING_TTL);
        return res;
    }
    if is_sensitive(&path) {
        let headers = res.headers_mut();
        headers.insert(header::CACHE_CONTROL, NO_STORE);
        headers.insert(header::PRAGMA, NO_CACHE);
    }
    res
}

fn is_public_branding(path: &str) -> bool {
    path == "/api/v2/branding" || path.starts_with("/api/v2/branding/logo")
}

fn is_sensitive(path: &str) -> bool {
    path.starts_with("/api/")
        || path == "/mcp"
        || path.starts_with("/mcp/")
        || path.starts_with("/oauth")
        || path.starts_with("/.well-known/")
}

#[cfg(test)]
mod tests {
    use super::{is_public_branding, is_sensitive};

    #[test]
    fn branding_is_short_cached_not_admin() {
        assert!(is_public_branding("/api/v2/branding"));
        assert!(is_public_branding("/api/v2/branding/logo"));
        assert!(!is_public_branding("/api/v2/admin/branding"));
    }

    #[test]
    fn api_mcp_oauth_are_sensitive() {
        assert!(is_sensitive("/api/v2/auth/me"));
        assert!(is_sensitive("/mcp"));
        assert!(is_sensitive("/oauth/token"));
        assert!(!is_sensitive("/health/live"));
    }
}
