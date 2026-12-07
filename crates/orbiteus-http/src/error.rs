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
    /// 401 — missing/invalid session.
    Unauthenticated,
    /// 401 — login failed.
    InvalidCredentials,
    /// 401 — refresh missing/expired (SPA should re-login).
    SessionExpired,
    /// 403 — CSRF header missing or mismatch.
    Csrf,
    /// 403 — missing permission.
    Forbidden,
    /// 400 — list query.
    Query(String),
    /// 412 — stale If-Match.
    Precondition {
        /// Current ETag.
        etag: String,
    },
    /// 409 — Idempotency-Key reused with another body.
    IdempotencyConflict,
    /// 409 — same key still running.
    IdempotencyInProgress,
    /// 429 — rate bucket exhausted.
    RateLimited {
        /// Seconds until the window ends.
        retry_after: u64,
    },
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
            Self::Unauthenticated => (
                StatusCode::UNAUTHORIZED,
                Problem::new(
                    "auth.unauthenticated",
                    "Unauthenticated",
                    401,
                    "No or invalid credentials.",
                    request_id,
                ),
            ),
            Self::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                Problem::new(
                    "auth.invalid_credentials",
                    "Invalid credentials",
                    401,
                    "Email or password is wrong.",
                    request_id,
                ),
            ),
            Self::SessionExpired => (
                StatusCode::UNAUTHORIZED,
                Problem::new(
                    "auth.session_expired",
                    "Session expired",
                    401,
                    "Refresh token is missing, expired, or already used.",
                    request_id,
                ),
            ),
            Self::Csrf => (
                StatusCode::FORBIDDEN,
                Problem::new(
                    "auth.csrf",
                    "CSRF failed",
                    403,
                    "X-CSRF-Token is missing or does not match.",
                    request_id,
                ),
            ),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                Problem::new(
                    "rbac.forbidden",
                    "Forbidden",
                    403,
                    "You do not have permission for this operation.",
                    request_id,
                ),
            ),
            Self::RateLimited { retry_after } => (
                StatusCode::TOO_MANY_REQUESTS,
                Problem::new(
                    "rate_limit.exceeded",
                    "Rate limit exceeded",
                    429,
                    format!("Retry after {retry_after} seconds."),
                    request_id,
                ),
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
            Self::Query(detail) => (
                StatusCode::BAD_REQUEST,
                Problem::new("validation.query", "Invalid query", 400, detail, request_id),
            ),
            Self::Precondition { .. } => (
                StatusCode::PRECONDITION_FAILED,
                Problem::new(
                    "precondition.failed",
                    "Precondition failed",
                    412,
                    "If-Match does not match the current ETag.",
                    request_id,
                ),
            ),
            Self::IdempotencyConflict => (
                StatusCode::CONFLICT,
                Problem::new(
                    "idempotency.conflict",
                    "Idempotency conflict",
                    409,
                    "Idempotency-Key was reused with a different request.",
                    request_id,
                ),
            ),
            Self::IdempotencyInProgress => (
                StatusCode::CONFLICT,
                Problem::new(
                    "idempotency.in_progress",
                    "Idempotency in progress",
                    409,
                    "The original request with this key is still running.",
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
        let retry_after = match &self {
            Self::RateLimited { retry_after } => Some(*retry_after),
            _ => None,
        };
        let request_id = "unknown";
        let etag = match &self {
            Self::Precondition { etag } => Some(etag.clone()),
            _ => None,
        };
        let (status, problem) = self.problem(request_id);
        let mut res = (status, Json(problem)).into_response();
        res.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        if let Some(tag) = etag
            && let Ok(v) = HeaderValue::from_str(&tag)
        {
            res.headers_mut().insert(header::ETAG, v);
        }
        if let Some(secs) = retry_after
            && let Ok(v) = HeaderValue::from_str(&secs.to_string())
        {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        res
    }
}
