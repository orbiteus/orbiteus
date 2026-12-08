//! Serve the built SPA from `ORB_WEB_DIST` (default `orbiteus-web/dist`).

use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Response};
use tokio::fs;
use tower::ServiceExt;
use tower_http::services::ServeDir;

use crate::error::ApiError;

/// Dist directory for the Vite build.
pub fn web_dist() -> PathBuf {
    std::env::var("ORB_WEB_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("orbiteus-web/dist"))
}

fn is_api(path: &str) -> bool {
    path.starts_with("/api")
        || path.starts_with("/health")
        || path.starts_with("/mcp")
        || path.starts_with("/oauth")
        || path.starts_with("/.well-known")
        || path.starts_with("/metrics")
}

/// `GET /` and unknown non-API GETs: SPA `index.html`, or a kernel page.
pub async fn index() -> Response {
    let index = web_dist().join("index.html");
    match fs::read_to_string(&index).await {
        Ok(html) => Html(html).into_response(),
        Err(_) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            KERNEL_HTML,
        )
            .into_response(),
    }
}

/// Fallback: static file from dist, else SPA index, else RFC 9457 404.
pub async fn fallback(uri: Uri) -> Response {
    let path = uri.path();
    if is_api(path) {
        return ApiError::NotFound.into_response();
    }
    let dist = web_dist();
    if !dist.join("index.html").is_file() {
        if path == "/" {
            return index().await;
        }
        return ApiError::NotFound.into_response();
    }
    let rel = path.trim_start_matches('/');
    if !rel.is_empty() {
        let candidate = dist.join(rel);
        if candidate.is_file()
            && is_inside(&dist, &candidate)
            && let Ok(req) = Request::builder().uri(uri.clone()).body(Body::empty())
            && let Ok(res) = ServeDir::new(&dist).oneshot(req).await
            && res.status().is_success()
        {
            return res.into_response();
        }
    }
    index().await
}

fn is_inside(root: &Path, file: &Path) -> bool {
    let Ok(root) = root.canonicalize() else {
        return false;
    };
    let Ok(file) = file.canonicalize() else {
        return false;
    };
    file.starts_with(root)
}

const KERNEL_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <title>Orbiteus</title>
  <style>
    body { font: 16px/1.4 system-ui, sans-serif; max-width: 40rem; margin: 4rem auto; color: #18181b; }
    code { background: #f4f4f5; padding: 0.1em 0.35em; }
  </style>
</head>
<body>
  <h1>Orbiteus kernel is running</h1>
  <p>This process is <code>orbiteusd</code> (API). The UI is missing because
  <code>orbiteus-web/dist</code> is not on disk.</p>
  <p>Build it, then restart:</p>
  <pre>pnpm --dir orbiteus-web build
cargo run -p orbiteusd -- serve</pre>
  <p>Health: <a href="/health/live">/health/live</a> ·
     <a href="/health/ready">/health/ready</a></p>
</body>
</html>
"#;
