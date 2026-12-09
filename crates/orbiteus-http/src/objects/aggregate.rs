//! `GET …/aggregate` (F3).

use axum::Json;
use axum::extract::{Path, Query, State};
use serde_json::{Value, json};

use orbiteus_modules::{FieldType, table_name};
use orbiteus_rbac::Op;
use orbiteus_store::objects::{CountMode, ListQuery, ident_ok};

use super::query::{self, ParsedList};
use super::scope::to_sql;
use super::tenant;
use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

/// Aggregate query params plus list filters.
#[utoipa::path(get, path = "/api/v2/objects/{module}/{object}/aggregate", operation_id = "get_api_v2_objects_module_object_aggregate", tag = "objects", summary = "Aggregate objects", responses((status = 200, description = "ok")))]
pub async fn aggregate(
    State(state): State<AppState>,
    user: AuthUser,
    Path((module, object)): Path<(String, String)>,
    Query(map): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    run(&state, &user, &module, &object, &map).await
}

/// Shared by REST and MCP.
pub async fn run(
    state: &AppState,
    user: &AuthUser,
    module: &str,
    object: &str,
    map: &std::collections::HashMap<String, String>,
) -> Result<Json<Value>, ApiError> {
    tenant::require(state, user.principal.tenant_id, module).await?;
    let Some((_, model)) = state.registry.object(module, object) else {
        return Err(ApiError::NotFound);
    };
    let key = format!("{module}.{object}");
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    if !state.policies.can(&user.principal, &roles, &key, Op::Read) {
        return Err(ApiError::Forbidden);
    }
    let op = map
        .get("op")
        .map(String::as_str)
        .ok_or_else(|| ApiError::Query("op is required".into()))?;
    if !matches!(op, "count" | "sum" | "avg" | "min" | "max") {
        return Err(ApiError::Query("op must be count|sum|avg|min|max".into()));
    }
    let field = map.get("field").cloned();
    if op != "count" {
        let f = field
            .as_deref()
            .ok_or_else(|| ApiError::Query("field is required".into()))?;
        let def = model
            .field
            .iter()
            .find(|x| x.name == f)
            .ok_or_else(|| ApiError::Query(format!("unknown field `{f}`")))?;
        match op {
            "sum" | "avg" if !matches!(def.ty, FieldType::Int | FieldType::Decimal) => {
                return Err(ApiError::Query("field must be int or decimal".into()));
            }
            "min" | "max"
                if !matches!(
                    def.ty,
                    FieldType::Int | FieldType::Decimal | FieldType::Date | FieldType::Datetime
                ) =>
            {
                return Err(ApiError::Query("field type not allowed for min/max".into()));
            }
            _ => {}
        }
        if !ident_ok(f) {
            return Err(ApiError::Query("invalid field".into()));
        }
    }
    let group_raw = map.get("group_by").cloned().unwrap_or_default();
    let group_parts: Vec<&str> = group_raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if group_parts.len() > 2 {
        return Err(ApiError::Query("group_by allows at most 2 fields".into()));
    }
    let mut groups = Vec::new();
    for g in &group_parts {
        let (col, bucket) = match g.split_once(':') {
            Some((c, b)) => (c, Some(b.to_string())),
            None => (*g, None),
        };
        if !ident_ok(col)
            && !matches!(
                col,
                "id" | "created_at" | "updated_at" | "created_by" | "updated_by" | "active"
            )
        {
            return Err(ApiError::Query(format!("invalid group_by `{g}`")));
        }
        groups.push((col.to_string(), bucket));
    }
    let limit: i64 = map
        .get("limit")
        .and_then(|s| s.parse().ok())
        .unwrap_or(100)
        .clamp(1, 1000);
    let expand: Vec<String> = map
        .get("expand")
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let filter_pairs: Vec<(String, String)> = map
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "op" | "field" | "group_by" | "expand" | "limit"))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let parsed: ParsedList = query::parse(model, &filter_pairs)?;
    let table = table_name(module, object);
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, &roles, &key, Op::Read),
        &user.principal,
        &roles,
    );
    let rows = orbiteus_store::objects::aggregate(
        &state.sqlx,
        ListQuery {
            table: &table,
            tenant_id: user.principal.tenant_id,
            active: parsed.active,
            filters: parsed.filters,
            q: parsed.q,
            scope,
            sort: vec![],
            limit,
            offset: 0,
            count: CountMode::None,
        },
        op,
        field.as_deref(),
        &groups,
        limit,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut out_groups = Vec::new();
    for g in rows {
        let mut key_obj = serde_json::Map::new();
        for (i, (col, _)) in groups.iter().enumerate() {
            key_obj.insert(col.clone(), json!(g.keys.get(i).cloned().flatten()));
        }
        out_groups.push(json!({
            "key": key_obj,
            "key_titles": {},
            "value": g.value,
            "count": g.count
        }));
    }
    if !expand.is_empty() {
        let mut items: Vec<Value> = out_groups
            .iter()
            .map(|g| g.get("key").cloned().unwrap_or(json!({})))
            .collect();
        super::expand::apply(state, user, &roles, model, &mut items, &expand).await?;
        for (g, item) in out_groups.iter_mut().zip(items) {
            if let Some(obj) = item.as_object() {
                let mut titles = serde_json::Map::new();
                for name in &expand {
                    let k = format!("{name}__title");
                    if let Some(t) = obj.get(&k) {
                        titles.insert(name.clone(), t.clone());
                    }
                }
                g["key_titles"] = json!(titles);
            }
        }
    }
    Ok(Json(json!({
        "op": op,
        "field": field,
        "groups": out_groups,
        "total_groups": out_groups.len()
    })))
}
