//! Generic object CRUD.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use orbiteus_core::{Principal, new_id};
use orbiteus_modules::{ObjectModel, table_name};
use orbiteus_rbac::Op;
use orbiteus_store::objects::{self as obj, ListQuery};
use orbiteus_store::{AuditEntry, Outcome};
use serde_json::{Value, json};
use uuid::Uuid;

use super::query::{self, ParsedList};
use super::scope::to_sql;
use super::validate;
use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::idempotency::{Stored, with_idempotency};
use crate::state::AppState;

fn object_key(module: &str, object: &str) -> String {
    format!("{module}.{object}")
}

fn resolve<'a>(
    state: &'a AppState,
    module: &str,
    object: &str,
) -> Result<(&'a ObjectModel, String), ApiError> {
    let Some((_m, model)) = state.registry.object(module, object) else {
        return Err(ApiError::NotFound);
    };
    let table = table_name(module, object);
    if !obj::ident_ok(&table) {
        return Err(ApiError::NotFound);
    }
    Ok((model, table))
}

async fn roles(state: &AppState, p: &Principal) -> Result<Vec<String>, ApiError> {
    state
        .role_cache
        .get(p.tenant_id, p.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))
}

fn store_err(e: orbiteus_store::StoreError) -> ApiError {
    match e {
        orbiteus_store::StoreError::Unique => ApiError::Unique("unique.violation".into()),
        orbiteus_store::StoreError::ObjectNotFound | orbiteus_store::StoreError::InvalidIdent => {
            ApiError::NotFound
        }
        orbiteus_store::StoreError::Precondition => ApiError::Precondition {
            etag: String::new(),
        },
        other => ApiError::Internal(other.to_string()),
    }
}

fn stored_record(status: u16, rec: Value) -> Stored {
    let etag = rec.get("etag").and_then(Value::as_str).map(str::to_string);
    Stored {
        status,
        body: rec,
        etag,
    }
}

fn json_record(rec: Value) -> Response {
    stored_record(200, rec).into_response(false)
}

fn if_match(headers: &HeaderMap) -> Result<Option<time::OffsetDateTime>, ApiError> {
    let Some(v) = headers.get(header::IF_MATCH) else {
        return Ok(None);
    };
    let s = v
        .to_str()
        .map_err(|_| ApiError::Query("If-Match is not valid".into()))?;
    obj::parse_etag(s)
        .ok_or_else(|| ApiError::Query("If-Match is not a valid ETag".into()))
        .map(Some)
}

fn idem_key(headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    let Some(v) = headers.get("idempotency-key") else {
        return Ok(None);
    };
    let s = v
        .to_str()
        .map_err(|_| ApiError::BadBody("Idempotency-Key is not valid".into()))?;
    if s.is_empty() || s.len() > 128 {
        return Err(ApiError::BadBody(
            "Idempotency-Key must be 1..=128 chars".into(),
        ));
    }
    Ok(Some(s.to_string()))
}

/// GET list.
pub async fn list_objects(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object)): Path<(String, String)>,
    Query(map): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, ApiError> {
    let (model, table) = resolve(&state, &module, &object)?;
    let key = object_key(&module, &object);
    let roles = roles(&state, &user.principal).await?;
    if !state.policies.can(&user.principal, &roles, &key, Op::Read) {
        return Err(ApiError::Forbidden);
    }
    let pairs: Vec<(String, String)> = map.into_iter().collect();
    let parsed: ParsedList = query::parse(model, &pairs)?;
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Read),
        &user.principal,
        &roles,
    );
    let result = obj::list(
        &state.sqlx,
        ListQuery {
            table: &table,
            tenant_id: user.principal.tenant_id,
            active: parsed.active,
            filters: parsed.filters,
            q: parsed.q,
            scope,
            sort: parsed.sort,
            limit: parsed.limit,
            offset: parsed.offset,
            count: parsed.count,
        },
    )
    .await
    .map_err(store_err)?;
    let mut body = json!({
        "items": result.items,
        "total": result.total,
        "limit": parsed.limit,
        "offset": parsed.offset,
    });
    if result.total_capped {
        body["total_capped"] = json!(true);
    }
    Ok(Json(body).into_response())
}

/// GET one.
pub async fn get_object(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
) -> Result<Response, ApiError> {
    let (_model, table) = resolve(&state, &module, &object)?;
    let key = object_key(&module, &object);
    let roles = roles(&state, &user.principal).await?;
    if !state.policies.can(&user.principal, &roles, &key, Op::Read) {
        return Err(ApiError::NotFound);
    }
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Read),
        &user.principal,
        &roles,
    );
    match obj::get(&state.sqlx, &table, user.principal.tenant_id, id, &scope)
        .await
        .map_err(store_err)?
    {
        Some(rec) => Ok(json_record(rec)),
        None => Err(ApiError::NotFound),
    }
}

/// POST create.
pub async fn create_object(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object)): Path<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    let key_hdr = idem_key(&headers)?;
    let path = format!("/api/v2/objects/{module}/{object}");
    with_idempotency(
        &state,
        &user,
        "POST",
        &path,
        key_hdr.as_deref(),
        &body,
        || async { create_inner(&state, &user, &module, &object, &body).await },
    )
    .await
}

async fn create_inner(
    state: &AppState,
    user: &AuthUser,
    module: &str,
    object: &str,
    body: &Bytes,
) -> Result<Stored, ApiError> {
    let (model, table) = resolve(state, module, object)?;
    let key = object_key(module, object);
    let roles = roles(state, &user.principal).await?;
    if !state
        .policies
        .can(&user.principal, &roles, &key, Op::Create)
    {
        return Err(ApiError::Forbidden);
    }
    let json: Value = serde_json::from_slice(body).map_err(|e| ApiError::BadBody(e.to_string()))?;
    let fields = validate::create_body(model, &json)?;
    if !state
        .policies
        .payload_allowed(&user.principal, &roles, &key, Op::Create, &fields)
    {
        return Err(ApiError::Forbidden);
    }
    let id = new_id();
    let rec = obj::insert(
        &state.sqlx,
        &table,
        user.principal.tenant_id,
        id,
        user.principal.user_id,
        &fields,
    )
    .await
    .map_err(store_err)?;
    let diff = validate::redact_diff(model, json!({"new": fields}));
    audit(
        state,
        user,
        &key,
        Some(id),
        "object.create",
        Outcome::Ok,
        Some(diff),
    )
    .await?;
    Ok(stored_record(201, rec))
}

/// PATCH.
pub async fn patch_object(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ApiError> {
    let key_hdr = idem_key(&headers)?;
    let path = format!("/api/v2/objects/{module}/{object}/{id}");
    let ifm = if_match(&headers)?;
    with_idempotency(
        &state,
        &user,
        "PATCH",
        &path,
        key_hdr.as_deref(),
        &body,
        || async { patch_inner(&state, &user, &module, &object, id, ifm, &body).await },
    )
    .await
}

async fn patch_inner(
    state: &AppState,
    user: &AuthUser,
    module: &str,
    object: &str,
    id: Uuid,
    if_match: Option<time::OffsetDateTime>,
    body: &Bytes,
) -> Result<Stored, ApiError> {
    let (model, table) = resolve(state, module, object)?;
    let key = object_key(module, object);
    let roles = roles(state, &user.principal).await?;
    if !state
        .policies
        .can(&user.principal, &roles, &key, Op::Update)
    {
        return Err(ApiError::Forbidden);
    }
    let json: Value = serde_json::from_slice(body).map_err(|e| ApiError::BadBody(e.to_string()))?;
    let fields = validate::patch_body(model, &json)?;
    if !state
        .policies
        .payload_allowed(&user.principal, &roles, &key, Op::Update, &fields)
    {
        return Err(ApiError::Forbidden);
    }
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Update),
        &user.principal,
        &roles,
    );
    let rec = match obj::update(
        &state.sqlx,
        &table,
        user.principal.tenant_id,
        id,
        user.principal.user_id,
        &fields,
        if_match,
        &scope,
    )
    .await
    {
        Ok(r) => r,
        Err(orbiteus_store::StoreError::Precondition) => {
            let etag = obj::current_etag(&state.sqlx, &table, user.principal.tenant_id, id)
                .await
                .map_err(store_err)?
                .unwrap_or_default();
            return Err(ApiError::Precondition { etag });
        }
        Err(e) => return Err(store_err(e)),
    };
    let diff = validate::redact_diff(model, json!({ "patch": fields }));
    audit(
        state,
        user,
        &key,
        Some(id),
        "object.update",
        Outcome::Ok,
        Some(diff),
    )
    .await?;
    Ok(stored_record(200, rec))
}

/// DELETE soft.
pub async fn delete_object(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let key_hdr = idem_key(&headers)?;
    let path = format!("/api/v2/objects/{module}/{object}/{id}");
    let ifm = if_match(&headers)?;
    with_idempotency(
        &state,
        &user,
        "DELETE",
        &path,
        key_hdr.as_deref(),
        b"",
        || async { delete_inner(&state, &user, &module, &object, id, ifm).await },
    )
    .await
}

async fn delete_inner(
    state: &AppState,
    user: &AuthUser,
    module: &str,
    object: &str,
    id: Uuid,
    if_match: Option<time::OffsetDateTime>,
) -> Result<Stored, ApiError> {
    let (model, table) = resolve(state, module, object)?;
    let key = object_key(module, object);
    let roles = roles(state, &user.principal).await?;
    if !state
        .policies
        .can(&user.principal, &roles, &key, Op::Delete)
    {
        return Err(ApiError::Forbidden);
    }
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Delete),
        &user.principal,
        &roles,
    );
    match obj::soft_delete(
        &state.sqlx,
        &table,
        user.principal.tenant_id,
        id,
        user.principal.user_id,
        if_match,
        &scope,
    )
    .await
    {
        Ok(_) => {}
        Err(orbiteus_store::StoreError::Precondition) => {
            let etag = obj::current_etag(&state.sqlx, &table, user.principal.tenant_id, id)
                .await
                .map_err(store_err)?
                .unwrap_or_default();
            return Err(ApiError::Precondition { etag });
        }
        Err(e) => return Err(store_err(e)),
    }
    let diff = validate::redact_diff(model, json!({"active": {"old": true, "new": false}}));
    audit(
        state,
        user,
        &key,
        Some(id),
        "object.delete",
        Outcome::Ok,
        Some(diff),
    )
    .await?;
    Ok(Stored {
        status: 204,
        body: Value::Null,
        etag: None,
    })
}

async fn audit(
    state: &AppState,
    user: &AuthUser,
    object: &str,
    record_id: Option<Uuid>,
    operation: &'static str,
    outcome: Outcome,
    diff: Option<Value>,
) -> Result<(), ApiError> {
    orbiteus_store::record_standalone(
        &state.sqlx,
        AuditEntry {
            principal: &user.principal,
            object: Some(object),
            record_id,
            operation,
            action_id: None,
            outcome,
            diff,
            metadata: json!({}),
        },
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))
}
