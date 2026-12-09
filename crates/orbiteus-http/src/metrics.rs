//! Prometheus text at `/metrics`.

use std::sync::OnceLock;

use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use prometheus::{Encoder, IntCounter, TextEncoder};

static KNOWLEDGE_SEARCHES: OnceLock<IntCounter> = OnceLock::new();

/// Increment `orb_knowledge_searches_total`.
pub fn inc_knowledge_searches() {
    let c = KNOWLEDGE_SEARCHES.get_or_init(|| {
        let c = IntCounter::new("orb_knowledge_searches_total", "knowledge search calls")
            .unwrap_or_else(|_| {
                IntCounter::new("orb_knowledge_searches_total_x", "knowledge search calls")
                    .expect("metric")
            });
        let _ = prometheus::register(Box::new(c.clone()));
        c
    });
    c.inc();
}

/// Encode the default process registry (empty until later cards).
#[utoipa::path(get, path = "/metrics", operation_id = "get_metrics", tag = "system", summary = "Prometheus metrics", responses((status = 200, description = "ok")))]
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
