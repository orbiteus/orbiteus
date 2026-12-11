//! Idempotency-Key for mutating HTTP (chapter 22).

use std::time::Duration;

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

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

async fn wait_for_winner(
    state: &AppState,
    tid: Uuid,
    uid: Uuid,
    key: &str,
    hash: &str,
) -> Result<Response, ApiError> {
    for _ in 0..80 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let mut tx = state
            .sqlx
            .begin()
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        let row = orbiteus_store::idempotency::fetch(&mut tx, tid, uid, key)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        tx.commit()
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        match row {
            Some(row) if row.request_hash != hash => return Err(ApiError::IdempotencyConflict),
            Some(row) if row.response_status.is_none() => continue,
            Some(row) => {
                let status = row.response_status.unwrap_or(200) as u16;
                let body = row.response_body.unwrap_or(Value::Null);
                let etag = body.get("etag").and_then(Value::as_str).map(str::to_string);
                return Ok(Stored { status, body, etag }.into_response(true));
            }
            None => continue,
        }
    }
    Err(ApiError::IdempotencyInProgress)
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
            if row.response_status.is_none() {
                return wait_for_winner(state, tid, uid, key, &hash).await;
            }
            let status = row.response_status.unwrap_or(200) as u16;
            let body = row.response_body.unwrap_or(Value::Null);
            let etag = body.get("etag").and_then(Value::as_str).map(str::to_string);
            return Ok(Stored {
                status,
                body,
                etag,
            }
            .into_response(true));
        }
        Ok(None) => {
            if let Err(e) =
                orbiteus_store::idempotency::insert_started(&mut tx, tid, uid, key, &hash).await
            {
                let race = matches!(e, orbiteus_store::StoreError::Unique);
                let _ = tx.rollback().await;
                if !race {
                    return Err(ApiError::Internal(e.to_string()));
                }
                return wait_for_winner(state, tid, uid, key, &hash).await;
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
            let rid = crate::request_id::current();
            let (status, problem) = e.problem(&rid);
            orbiteus_store::idempotency::store_response(
                &mut tx2,
                tid,
                uid,
                key,
                i32::from(status.as_u16()),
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
