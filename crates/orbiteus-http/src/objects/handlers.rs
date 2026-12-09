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
#[utoipa::path(get, path = "/api/v2/objects/{module}/{object}", operation_id = "get_api_v2_objects_module_object", tag = "objects", summary = "List objects", responses((status = 200, description = "ok")))]
pub async fn list_objects(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object)): Path<(String, String)>,
    Query(map): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, ApiError> {
    super::tenant::require(&state, user.principal.tenant_id, &module).await?;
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
    if !parsed.expand.is_empty()
        && let Some(arr) = body.get_mut("items").and_then(Value::as_array_mut)
    {
        super::expand::apply(&state, &user, &roles, model, arr, &parsed.expand).await?;
    }
    Ok(Json(body).into_response())
}

/// GET one.
#[utoipa::path(get, path = "/api/v2/objects/{module}/{object}/{id}", operation_id = "get_api_v2_objects_module_object_id", tag = "objects", summary = "Get object", responses((status = 200, description = "ok")))]
pub async fn get_object(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object, id)): Path<(String, String, Uuid)>,
    Query(map): Query<std::collections::HashMap<String, String>>,
) -> Result<Response, ApiError> {
    super::tenant::require(&state, user.principal.tenant_id, &module).await?;
    let (model, table) = resolve(&state, &module, &object)?;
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
        Some(mut rec) => {
            if let Some(raw) = map.get("expand") {
                let expand: Vec<String> = raw
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                let mut items = vec![rec];
                super::expand::apply(&state, &user, &roles, model, &mut items, &expand).await?;
                rec = items.remove(0);
            }
            Ok(json_record(rec))
        }
        None => Err(ApiError::NotFound),
    }
}

/// POST create.
#[utoipa::path(post, path = "/api/v2/objects/{module}/{object}", operation_id = "post_api_v2_objects_module_object", tag = "objects", summary = "Create object", responses((status = 200, description = "ok")))]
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
    super::tenant::require(state, user.principal.tenant_id, module).await?;
    let json: Value = serde_json::from_slice(body).map_err(|e| ApiError::BadBody(e.to_string()))?;
    let mut fields = validate::create_body(model, &json)?;
    if !state
        .policies
        .payload_allowed(&user.principal, &roles, &key, Op::Create, &fields)
    {
        return Err(ApiError::Forbidden);
    }
    let id = new_id();
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    for f in &model.field {
        if let Some(pat) = &f.sequence {
            let v = orbiteus_store::sequences::next_formatted(
                &mut tx,
                user.principal.tenant_id,
                &key,
                &f.name,
                pat,
                time::OffsetDateTime::now_utc(),
            )
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
            fields.insert(f.name.clone(), json!(v));
        }
    }
    let cols = validate::write_cols(model, &fields);
    let rec = obj::insert(
        &mut tx,
        &table,
        user.principal.tenant_id,
        id,
        user.principal.user_id,
        &cols,
    )
    .await
    .map_err(store_err)?;
    if module == "knowledge" && object == "document" {
        crate::knowledge::after_document_write(&mut tx, user.principal.tenant_id, id, true).await?;
    }
    let diff = validate::redact_diff(model, json!({"new": fields}));
    audit_tx(
        &mut tx,
        user,
        &key,
        Some(id),
        "object.create",
        Outcome::Ok,
        Some(diff),
    )
    .await?;
    crate::webhooks::enqueue_event(
        &mut tx,
        user.principal.tenant_id,
        &format!("{key}.created"),
        &key,
        id,
        rec.clone(),
        &[],
    )
    .await?;
    enqueue_embed(
        &mut tx,
        model,
        module,
        object,
        id,
        user.principal.tenant_id,
        true,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(user.principal.tenant_id, &key, Some(id), "create")
        .await;
    Ok(stored_record(201, rec))
}

/// PATCH.
#[utoipa::path(patch, path = "/api/v2/objects/{module}/{object}/{id}", operation_id = "patch_api_v2_objects_module_object_id", tag = "objects", summary = "Update object", responses((status = 200, description = "ok")))]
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
    super::tenant::require(state, user.principal.tenant_id, module).await?;
    let (model, table) = resolve(state, module, object)?;
    let key = object_key(module, object);
    let roles = roles(state, &user.principal).await?;
    if !state
        .policies
        .can(&user.principal, &roles, &key, Op::Update)
    {
        return Err(ApiError::NotFound);
    }
    let json: Value = serde_json::from_slice(body).map_err(|e| ApiError::BadBody(e.to_string()))?;
    let fields = validate::patch_body(model, &json)?;
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Update),
        &user.principal,
        &roles,
    );
    let existing = obj::get(&state.sqlx, &table, user.principal.tenant_id, id, &scope)
        .await
        .map_err(store_err)?
        .ok_or(ApiError::NotFound)?;
    let mut merged = existing
        .as_object()
        .cloned()
        .ok_or_else(|| ApiError::Internal("row json".into()))?;
    for (k, v) in &fields {
        merged.insert(k.clone(), v.clone());
    }
    merged.remove("etag");
    if !state
        .policies
        .payload_allowed(&user.principal, &roles, &key, Op::Update, &merged)
    {
        return Err(ApiError::Forbidden);
    }
    let cols = validate::write_cols(model, &fields);
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let rec = match obj::update(
        &mut tx,
        &state.sqlx,
        &table,
        user.principal.tenant_id,
        id,
        user.principal.user_id,
        &cols,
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
    if module == "knowledge" && object == "document" {
        let reingest = fields.contains_key("content_text");
        crate::knowledge::after_document_write(&mut tx, user.principal.tenant_id, id, reingest)
            .await?;
    }
    if module == "knowledge" && object == "collection" {
        crate::knowledge::after_collection_patch(&mut tx, user.principal.tenant_id, id).await?;
    }
    let diff = validate::redact_diff(model, json!({ "patch": fields }));
    audit_tx(
        &mut tx,
        user,
        &key,
        Some(id),
        "object.update",
        Outcome::Ok,
        Some(diff),
    )
    .await?;
    let changed: Vec<String> = fields.keys().cloned().collect();
    crate::webhooks::enqueue_event(
        &mut tx,
        user.principal.tenant_id,
        &format!("{key}.updated"),
        &key,
        id,
        rec.clone(),
        &changed,
    )
    .await?;
    let embed = model.embed_fields.iter().any(|f| fields.contains_key(f));
    enqueue_embed(
        &mut tx,
        model,
        module,
        object,
        id,
        user.principal.tenant_id,
        embed,
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(user.principal.tenant_id, &key, Some(id), "update")
        .await;
    Ok(stored_record(200, rec))
}

/// DELETE soft.
#[utoipa::path(delete, path = "/api/v2/objects/{module}/{object}/{id}", operation_id = "delete_api_v2_objects_module_object_id", tag = "objects", summary = "Soft-delete object", responses((status = 200, description = "ok")))]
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
    super::tenant::require(state, user.principal.tenant_id, module).await?;
    let (model, table) = resolve(state, module, object)?;
    let key = object_key(module, object);
    let roles = roles(state, &user.principal).await?;
    if !state
        .policies
        .can(&user.principal, &roles, &key, Op::Delete)
    {
        return Err(ApiError::NotFound);
    }
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Delete),
        &user.principal,
        &roles,
    );
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    match obj::soft_delete(
        &mut tx,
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
        Ok(()) => {
            if module == "knowledge" && object == "document" {
                crate::knowledge::after_document_delete(&mut tx, user.principal.tenant_id, id)
                    .await?;
            }
        }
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
    audit_tx(
        &mut tx,
        user,
        &key,
        Some(id),
        "object.delete",
        Outcome::Ok,
        Some(diff),
    )
    .await?;
    crate::webhooks::enqueue_event(
        &mut tx,
        user.principal.tenant_id,
        &format!("{key}.deleted"),
        &key,
        id,
        json!({}),
        &[],
    )
    .await?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    state
        .notify_object(user.principal.tenant_id, &key, Some(id), "delete")
        .await;
    Ok(Stored {
        status: 204,
        body: Value::Null,
        etag: None,
    })
}

async fn audit_tx(
    tx: &mut orbiteus_store::PgTransaction<'_>,
    user: &AuthUser,
    object: &str,
    record_id: Option<Uuid>,
    operation: &'static str,
    outcome: Outcome,
    diff: Option<Value>,
) -> Result<(), ApiError> {
    orbiteus_store::record(
        tx,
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

async fn enqueue_embed(
    tx: &mut orbiteus_store::PgTransaction<'_>,
    model: &ObjectModel,
    module: &str,
    object: &str,
    record_id: Uuid,
    tenant_id: Uuid,
    _force: bool,
) -> Result<(), ApiError> {
    if model.embed_fields.is_empty() {
        return Ok(());
    }
    orbiteus_store::enqueue(
        tx,
        tenant_id,
        "knowledge.embed_record",
        json!({
            "object": format!("{module}.{object}"),
            "record_id": record_id,
            "fields": model.embed_fields,
        }),
        None,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(())
}
