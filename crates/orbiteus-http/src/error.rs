//! `ApiError` → RFC 9457 problem+json.

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orbiteus_core::{FieldError, Problem};

/// HTTP API failure. Handlers return `Result<_, ApiError>`.
#[derive(Debug)]
pub enum ApiError {
    /// 404 — no such route or record.
    NotFound,
    /// 400 — malformed JSON.
    BadBody(String),
    /// 422 — field validation.
    Validation(Vec<FieldError>),
    /// 409 — unique constraint (tenant slug, …).
    Unique(String),
    /// 503 — dependency down (`/health/ready`).
    NotReady {
        /// `ok` or `down`.
        db: &'static str,
        /// `ok` or `down`.
        redis: &'static str,
    },
    /// Bug.
    Internal(String),
}

impl ApiError {
    fn problem(&self, request_id: &str) -> (StatusCode, Problem) {
        match self {
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                Problem::new(
                    "object.not_found",
                    "Not found",
                    404,
                    "No resource matches this request.",
                    request_id,
                ),
            ),
            Self::BadBody(detail) => (
                StatusCode::BAD_REQUEST,
                Problem::new("validation.body", "Malformed JSON", 400, detail, request_id),
            ),
            Self::Validation(errors) => {
                let mut p = Problem::new(
                    "validation.failed",
                    "Validation failed",
                    422,
                    format!("{} fields are invalid.", errors.len()),
                    request_id,
                );
                p.errors = errors.clone();
                (StatusCode::UNPROCESSABLE_ENTITY, p)
            }
            Self::Unique(detail) => (
                StatusCode::CONFLICT,
                Problem::new("unique.violation", "Conflict", 409, detail, request_id),
            ),
            Self::NotReady { .. } => (
                StatusCode::SERVICE_UNAVAILABLE,
                Problem::new(
                    "internal",
                    "Not ready",
                    503,
                    "A dependency is down.",
                    request_id,
                ),
            ),
            Self::Internal(_) => {
                tracing::error!(error = ?self, "internal api error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Problem::new(
                        "internal",
                        "Internal error",
                        500,
                        "An internal error occurred.",
                        request_id,
                    ),
                )
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let Self::NotReady { db, redis } = self {
            let body = serde_json::json!({ "db": db, "redis": redis });
            return (StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response();
        }
        let request_id = "unknown";
        let (status, problem) = self.problem(request_id);
        let mut res = (status, Json(problem)).into_response();
        res.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        res
    }
}
