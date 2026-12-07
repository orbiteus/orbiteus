//! Prometheus text at `/metrics`.

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use prometheus::{Encoder, TextEncoder};

/// Encode the default process registry (empty until later cards).
pub async fn metrics() -> (StatusCode, HeaderMap, String) {
    let encoder = TextEncoder::new();
    let metric_families = prometheus::gather();
    let mut buf = Vec::new();
    if encoder.encode(&metric_families, &mut buf).is_err() {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            HeaderMap::new(),
            String::new(),
        );
    }
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    (
        StatusCode::OK,
        headers,
        String::from_utf8(buf).unwrap_or_default(),
    )
}
