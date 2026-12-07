//! Axum router: health, metrics, system status, 404 problem+json.

use axum::Router;
use axum::http::{HeaderName, HeaderValue, Request};
use axum::routing::get;
use orbiteus_core::new_id;
use tower_http::request_id::{
    MakeRequestId, PropagateRequestIdLayer, RequestId, SetRequestIdLayer,
};
use tower_http::trace::TraceLayer;

use crate::error::ApiError;
use crate::health::{live, ready};
use crate::metrics::metrics;
use crate::state::AppState;
use crate::status::system_status;

const X_REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

#[derive(Clone, Default)]
struct MakeRequestV7;

impl MakeRequestId for MakeRequestV7 {
    fn make_request_id<B>(&mut self, _request: &Request<B>) -> Option<RequestId> {
        let id = new_id().to_string();
        HeaderValue::from_str(&id).ok().map(RequestId::from)
    }
}

async fn not_found() -> ApiError {
    ApiError::NotFound
}

/// Kernel HTTP surface (T03).
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/api/v2/system/status", get(system_status))
        .fallback(not_found)
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(X_REQUEST_ID))
        .layer(SetRequestIdLayer::new(X_REQUEST_ID, MakeRequestV7))
}
