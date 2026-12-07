//! Idempotency-Key for mutating HTTP (chapter 22).

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

/// JSON (or empty) HTTP result we can persist and replay.
pub struct Stored {
    /// HTTP status.
    pub status: u16,
    /// JSON body; `Null` for 204.
    pub body: Value,
    /// Optional ETag.
    pub etag: Option<String>,
}

impl Stored {
    /// Convert to an Axum response.
    pub fn into_response(self, replayed: bool) -> Response {
        let code = StatusCode::from_u16(self.status).unwrap_or(StatusCode::OK);
        let mut res = if self.status == 204 || self.body.is_null() {
            code.into_response()
        } else {
            (code, axum::Json(self.body)).into_response()
        };
        if let Some(tag) = self.etag
            && let Ok(v) = HeaderValue::from_str(&tag)
        {
            res.headers_mut().insert(header::ETAG, v);
        }
        if replayed {
            res.headers_mut().insert(
                header::HeaderName::from_static("idempotent-replayed"),
                HeaderValue::from_static("true"),
            );
        }
        res
    }
}

fn request_hash(method: &str, path: &str, body: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(method.as_bytes());
    h.update(b" ");
    h.update(path.as_bytes());
    h.update(b"\n");
    h.update(body);
    h.finalize().iter().fold(String::new(), |mut acc, b| {
        use std::fmt::Write as _;
        let _ = write!(acc, "{b:02x}");
        acc
    })
}

/// Run `f` or replay a stored 2xx/4xx.
pub async fn with_idempotency<F, Fut>(
    state: &AppState,
    user: &AuthUser,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: &[u8],
    f: F,
) -> Result<Response, ApiError>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<Stored, ApiError>>,
{
    let Some(key) = key else {
        return Ok(f().await?.into_response(false));
    };
    let hash = request_hash(method, path, body);
    let tid = user.principal.tenant_id;
    let uid = user.principal.user_id;
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    match orbiteus_store::idempotency::fetch(&mut tx, tid, uid, key).await {
        Ok(Some(row)) => {
            tx.commit()
                .await
                .map_err(|e| ApiError::Internal(e.to_string()))?;
            if row.request_hash != hash {
                return Err(ApiError::IdempotencyConflict);
            }
            let Some(status) = row.response_status else {
                return Err(ApiError::IdempotencyInProgress);
            };
            let body = row.response_body.unwrap_or(Value::Null);
            let etag = body.get("etag").and_then(Value::as_str).map(str::to_string);
            return Ok(Stored {
                status: status as u16,
                body,
                etag,
            }
            .into_response(true));
        }
        Ok(None) => {
            if let Err(e) =
                orbiteus_store::idempotency::insert_started(&mut tx, tid, uid, key, &hash).await
            {
                let race = matches!(
                    e,
                    orbiteus_store::StoreError::Sqlx(sqlx::Error::Database(ref d))
                        if d.code().as_deref() == Some("23505")
                );
                return Err(if race {
                    ApiError::IdempotencyInProgress
                } else {
                    ApiError::Internal(e.to_string())
                });
            }
            tx.commit()
                .await
                .map_err(|e| ApiError::Internal(e.to_string()))?;
        }
        Err(e) => return Err(ApiError::Internal(e.to_string())),
    }

    let result = f().await;
    let mut tx2 = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    match &result {
        Ok(stored) => {
            let status = i32::from(stored.status);
            if (200..500).contains(&status) {
                orbiteus_store::idempotency::store_response(
                    &mut tx2,
                    tid,
                    uid,
                    key,
                    status,
                    stored.body.clone(),
                )
                .await
                .map_err(|e| ApiError::Internal(e.to_string()))?;
            } else {
                orbiteus_store::idempotency::delete_key(&mut tx2, tid, uid, key)
                    .await
                    .map_err(|e| ApiError::Internal(e.to_string()))?;
            }
        }
        Err(ApiError::Internal(_)) => {
            let _ = orbiteus_store::idempotency::delete_key(&mut tx2, tid, uid, key).await;
        }
        Err(e) => {
            let (status, problem) = e.problem_for_store();
            orbiteus_store::idempotency::store_response(
                &mut tx2,
                tid,
                uid,
                key,
                status,
                serde_json::to_value(&problem).unwrap_or(Value::Null),
            )
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        }
    }
    tx2.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(result?.into_response(false))
}

impl ApiError {
    pub(crate) fn problem_for_store(&self) -> (i32, orbiteus_core::Problem) {
        let (status, problem) = match self {
            Self::NotFound => (404, "object.not_found"),
            Self::BadBody(_) => (400, "validation.body"),
            Self::Validation(_) => (422, "validation.failed"),
            Self::Unique(_) => (409, "unique.violation"),
            Self::Unauthenticated => (401, "auth.unauthenticated"),
            Self::InvalidCredentials => (401, "auth.invalid_credentials"),
            Self::SessionExpired => (401, "auth.session_expired"),
            Self::Csrf => (403, "auth.csrf"),
            Self::Forbidden => (403, "rbac.forbidden"),
            Self::Query(_) => (400, "validation.query"),
            Self::Precondition { .. } => (412, "precondition.failed"),
            Self::IdempotencyConflict => (409, "idempotency.conflict"),
            Self::IdempotencyInProgress => (409, "idempotency.in_progress"),
            Self::RateLimited { .. } => (429, "rate_limit.exceeded"),
            Self::NotReady { .. } | Self::Internal(_) => (500, "internal"),
        };
        (
            status,
            orbiteus_core::Problem::new(problem, problem, status as u16, "", "unknown"),
        )
    }
}
