//! Request id for problem+json (must match `X-Request-Id`).

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

tokio::task_local! {
    static REQUEST_ID: String;
}

/// Value for this task, or `unknown`.
pub fn current() -> String {
    REQUEST_ID
        .try_with(Clone::clone)
        .unwrap_or_else(|_| "unknown".into())
}

/// Runs the rest of the stack with the request id from the header
/// (set by `SetRequestIdLayer` outside this middleware).
pub async fn scope(req: Request, next: Next) -> Response {
    let id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown")
        .to_string();
    REQUEST_ID.scope(id, next.run(req)).await
}
