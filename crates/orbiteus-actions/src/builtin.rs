//! Built-in search/get/create/update.

use orbiteus_core::Principal;
use orbiteus_modules::{FieldType, ObjectModel, table_name};
use orbiteus_rbac::{Op, PolicySet};
use orbiteus_store::objects::{
    self as obj, Cell, Clause, Cmp, CountMode, ListQuery, SortSpec, parse_etag,
};
use orbiteus_store::{AuditEntry, Outcome, PgTransaction};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::ActionError;
use crate::scope::to_sql;
use crate::write::{create_cols, patch_cols};

pub struct Ctx<'a> {
    pub pool: &'a sqlx::PgPool,
    pub policies: &'a PolicySet,
    pub roles: &'a [String],
    pub principal: &'a Principal,
}

fn split_object(object: &str) -> Result<(&str, &str), ActionError> {
    object
        .split_once('.')
        .ok_or_else(|| ActionError::Internal(format!("bad object id `{object}`")))
}

fn resolve_model<'a>(
    registry: &'a orbiteus_modules::ModuleRegistry,
    object: &str,
) -> Result<(&'a ObjectModel, String), ActionError> {
    let (module, name) = split_object(object)?;
    let Some((_m, model)) = registry.object(module, name) else {
        return Err(ActionError::NotFound);
    };
    let table = table_name(module, name);
    if !obj::ident_ok(&table) {
        return Err(ActionError::Internal("bad table".into()));
    }
    Ok((model, table))
}

fn parse_iso_date(s: &str) -> Option<time::Date> {
    let mut it = s.split('-');
    let y = it.next()?.parse::<i32>().ok()?;
    let m = it.next()?.parse::<u8>().ok()?;
    let d = it.next()?.parse::<u8>().ok()?;
    if it.next().is_some() {
        return None;
    }
    let month = time::Month::try_from(m).ok()?;
    time::Date::from_calendar_date(y, month, d).ok()
}

fn cell_json(ty: FieldType, v: &Value) -> Result<Cell, ActionError> {
    if v.is_null() {
        return Ok(Cell::Null);
    }
    match ty {
        FieldType::Bool => v
            .as_bool()
            .map(Cell::Bool)
            .ok_or_else(|| ActionError::Internal("bool".into())),
        FieldType::Int => v
            .as_i64()
            .map(Cell::I64)
            .ok_or_else(|| ActionError::Internal("int".into())),
        FieldType::Uuid | FieldType::Ref => v
            .as_str()
            .and_then(|s| Uuid::parse_str(s).ok())
            .map(Cell::Uuid)
            .ok_or_else(|| ActionError::Internal("uuid".into())),
        FieldType::Datetime => v
            .as_str()
            .and_then(|s| {
                time::OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339).ok()
            })
            .map(Cell::Ts)
            .ok_or_else(|| ActionError::Internal("datetime".into())),
        FieldType::Json => Ok(Cell::Json(v.clone())),
        FieldType::Date => v
            .as_str()
            .and_then(parse_iso_date)
            .map(Cell::Date)
            .ok_or_else(|| ActionError::Internal("date".into())),
        FieldType::String | FieldType::Text | FieldType::Enum | FieldType::Decimal => match v {
            Value::String(s) => Ok(Cell::Text(s.clone())),
            Value::Number(n) => Ok(Cell::Text(n.to_string())),
            other => Ok(Cell::Text(other.to_string())),
        },
    }
}

fn ty_of(model: &ObjectModel, name: &str) -> Result<FieldType, ActionError> {
    if let Some(f) = model.field.iter().find(|f| f.name == name) {
        return Ok(f.ty);
    }
    match name {
        "id" | "created_by" | "updated_by" => Ok(FieldType::Uuid),
        "created_at" | "updated_at" | "source_synced_at" => Ok(FieldType::Datetime),
        "active" => Ok(FieldType::Bool),
        "source_system" | "source_id" | "number" => Ok(FieldType::String),
        _ => Err(ActionError::Internal(format!("unknown field `{name}`"))),
    }
}

fn filter_clauses(model: &ObjectModel, filters: &Value) -> Result<Vec<Clause>, ActionError> {
    let Some(arr) = filters.as_array() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in arr {
        let field = item
            .get("field")
            .and_then(Value::as_str)
            .ok_or_else(|| ActionError::Internal("filter.field".into()))?;
        if !obj::ident_ok(field) {
            return Err(ActionError::Internal("bad filter field".into()));
        }
        let op = item.get("op").and_then(Value::as_str).unwrap_or("eq");
        let val = item.get("value").cloned().unwrap_or(Value::Null);
        if op == "is_null" || op == "isnull" {
            let is_null = val.as_bool().unwrap_or(true);
            out.push(Clause {
                column: field.into(),
                op: if is_null { Cmp::IsNull } else { Cmp::IsNotNull },
                value: Cell::Null,
            });
            continue;
        }
        let cmp = match op {
            "eq" => Cmp::Eq,
            "ne" => Cmp::Ne,
            "gt" => Cmp::Gt,
            "gte" => Cmp::Gte,
            "lt" => Cmp::Lt,
            "lte" => Cmp::Lte,
            "in" => Cmp::In,
            "contains" => Cmp::Contains,
            "startswith" => Cmp::StartsWith,
            other => return Err(ActionError::Internal(format!("bad filter op `{other}`"))),
        };
        let ty = ty_of(model, field)?;
        let cell = if cmp == Cmp::In {
            let texts = match &val {
                Value::Array(a) => a
                    .iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect(),
                Value::String(s) => s.split(',').map(|p| p.to_string()).collect(),
                _ => vec![val.to_string()],
            };
            Cell::Texts(texts)
        } else {
            cell_json(ty, &val)?
        };
        out.push(Clause {
            column: field.into(),
            op: cmp,
            value: cell,
        });
    }
    Ok(out)
}

fn parse_sort(model: &ObjectModel, raw: Option<&str>) -> Vec<SortSpec> {
    let spec = raw.unwrap_or(&model.default_sort);
    let mut out = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (desc, name) = if let Some(n) = part.strip_prefix('-') {
            (true, n)
        } else {
            (false, part)
        };
        if obj::ident_ok(name) {
            out.push(SortSpec {
                column: name.into(),
                desc,
            });
        }
    }
    if out.is_empty() {
        out.push(SortSpec {
            column: "created_at".into(),
            desc: true,
        });
    }
    out
}

fn project(items: Vec<Value>, fields: Option<&Value>) -> Vec<Value> {
    let Some(arr) = fields.and_then(Value::as_array) else {
        return items;
    };
    let keep: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
    items
        .into_iter()
        .map(|item| {
            let Some(obj) = item.as_object() else {
                return item;
            };
            let mut m = serde_json::Map::new();
            for k in &keep {
                if let Some(v) = obj.get(*k) {
                    m.insert((*k).to_string(), v.clone());
                }
            }
            if let Some(v) = obj.get("id") {
                m.entry("id".to_string()).or_insert(v.clone());
            }
            Value::Object(m)
        })
        .collect()
}

/// `builtin:search`.
pub async fn search(
    ctx: &Ctx<'_>,
    registry: &orbiteus_modules::ModuleRegistry,
    object: &str,
    params: &Value,
) -> Result<Value, ActionError> {
    let (model, table) = resolve_model(registry, object)?;
    if !ctx.policies.can(ctx.principal, ctx.roles, object, Op::Read) {
        return Err(ActionError::Forbidden);
    }
    let filters = filter_clauses(model, &params["filter"])?;
    let limit = params["limit"].as_i64().unwrap_or(50).clamp(1, 500);
    let sort = parse_sort(model, params["sort"].as_str());
    let q = params.get("q").and_then(Value::as_str).map(|text| {
        let cols: Vec<String> = model
            .field
            .iter()
            .filter(|f| f.searchable)
            .map(|f| f.name.clone())
            .collect();
        (cols, text.to_string())
    });
    let count = match params.get("count").and_then(Value::as_str) {
        Some("capped") => CountMode::Capped,
        Some("none") => CountMode::None,
        _ => CountMode::Exact,
    };
    let scope = to_sql(
        ctx.policies
            .scope(ctx.principal, ctx.roles, object, Op::Read),
        ctx.principal,
        ctx.roles,
    );
    let result = obj::list(
        ctx.pool,
        ListQuery {
            table: &table,
            tenant_id: ctx.principal.tenant_id,
            active: Some(true),
            filters,
            q,
            scope,
            sort,
            limit,
            offset: 0,
            count,
        },
    )
    .await
    .map_err(|e| ActionError::Internal(e.to_string()))?;
    let items = project(result.items, params.get("fields"));
    Ok(json!({ "items": items, "total": result.total }))
}

/// `builtin:get`.
pub async fn get(
    ctx: &Ctx<'_>,
    registry: &orbiteus_modules::ModuleRegistry,
    object: &str,
    input: &Value,
) -> Result<Value, ActionError> {
    let (_model, table) = resolve_model(registry, object)?;
    if !ctx.policies.can(ctx.principal, ctx.roles, object, Op::Read) {
        return Err(ActionError::Forbidden);
    }
    let id = input
        .get("id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| ActionError::Internal("id".into()))?;
    let scope = to_sql(
        ctx.policies
            .scope(ctx.principal, ctx.roles, object, Op::Read),
        ctx.principal,
        ctx.roles,
    );
    obj::get(ctx.pool, &table, ctx.principal.tenant_id, id, &scope)
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?
        .ok_or(ActionError::ObjectNotFound)
}

/// `builtin:create`.
pub async fn create(
    tx: &mut PgTransaction<'_>,
    ctx: &Ctx<'_>,
    registry: &orbiteus_modules::ModuleRegistry,
    object: &str,
    action_id: &str,
    params: &Value,
    input: &Value,
) -> Result<Value, ActionError> {
    let (model, table) = resolve_model(registry, object)?;
    if !ctx
        .policies
        .can(ctx.principal, ctx.roles, object, Op::Create)
    {
        return Err(ActionError::Forbidden);
    }
    let defaults = params.get("defaults").cloned().unwrap_or(json!({}));
    let cols = create_cols(model, &defaults, input)?;
    let mut fields = serde_json::Map::new();
    for c in &cols {
        fields.insert(c.name.clone(), c.value.clone());
    }
    if !ctx
        .policies
        .payload_allowed(ctx.principal, ctx.roles, object, Op::Create, &fields)
    {
        return Err(ActionError::Forbidden);
    }
    let id = orbiteus_core::new_id();
    let rec = obj::insert(
        tx,
        &table,
        ctx.principal.tenant_id,
        id,
        ctx.principal.user_id,
        &cols,
    )
    .await
    .map_err(|e| match e {
        orbiteus_store::StoreError::Unique => ActionError::Unique,
        other => ActionError::Internal(other.to_string()),
    })?;
    orbiteus_store::record(
        tx,
        AuditEntry {
            principal: ctx.principal,
            object: Some(object),
            record_id: Some(id),
            operation: "object.create",
            action_id: Some(action_id),
            outcome: Outcome::Ok,
            diff: Some(json!({"new": fields})),
            metadata: json!({}),
        },
    )
    .await
    .map_err(|e| ActionError::Internal(e.to_string()))?;
    Ok(rec)
}

/// `builtin:update`.
pub async fn update(
    tx: &mut PgTransaction<'_>,
    ctx: &Ctx<'_>,
    registry: &orbiteus_modules::ModuleRegistry,
    object: &str,
    action_id: &str,
    input: &Value,
) -> Result<Value, ActionError> {
    let (model, table) = resolve_model(registry, object)?;
    if !ctx
        .policies
        .can(ctx.principal, ctx.roles, object, Op::Update)
    {
        return Err(ActionError::Forbidden);
    }
    let id = input
        .get("id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| ActionError::Internal("id".into()))?;
    let patch = input.get("patch").cloned().unwrap_or(json!({}));
    let cols = patch_cols(model, &patch)?;
    let if_match = input
        .get("etag")
        .and_then(Value::as_str)
        .and_then(parse_etag);
    let scope = to_sql(
        ctx.policies
            .scope(ctx.principal, ctx.roles, object, Op::Update),
        ctx.principal,
        ctx.roles,
    );
    let rec = match obj::update(
        tx,
        ctx.pool,
        &table,
        ctx.principal.tenant_id,
        id,
        ctx.principal.user_id,
        &cols,
        if_match,
        &scope,
    )
    .await
    {
        Ok(r) => r,
        Err(orbiteus_store::StoreError::Precondition) => {
            let etag = obj::current_etag(ctx.pool, &table, ctx.principal.tenant_id, id)
                .await
                .map_err(|e| ActionError::Internal(e.to_string()))?
                .unwrap_or_default();
            return Err(ActionError::Precondition { etag });
        }
        Err(orbiteus_store::StoreError::ObjectNotFound) => return Err(ActionError::ObjectNotFound),
        Err(e) => return Err(ActionError::Internal(e.to_string())),
    };
    orbiteus_store::record(
        tx,
        AuditEntry {
            principal: ctx.principal,
            object: Some(object),
            record_id: Some(id),
            operation: "object.update",
            action_id: Some(action_id),
            outcome: Outcome::Ok,
            diff: Some(json!({"patch": patch})),
            metadata: json!({}),
        },
    )
    .await
    .map_err(|e| ActionError::Internal(e.to_string()))?;
    Ok(rec)
}
