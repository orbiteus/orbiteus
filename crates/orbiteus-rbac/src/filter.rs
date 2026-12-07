//! Filter compile, SQL fragments, in-memory eval (create/update).

use serde_json::Value;
use uuid::Uuid;

use crate::error::RbacError;
use orbiteus_core::Principal;

/// One compiled clause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// Column (registry identifier).
    pub field: String,
    /// Operator.
    pub op: FilterOp,
    /// Literal or variable.
    pub value: FilterValue,
}

/// Operators from chapter 21.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOp {
    /// `=`.
    Eq,
    /// `<>`.
    Ne,
    /// `>`.
    Gt,
    /// `>=`.
    Gte,
    /// `<`.
    Lt,
    /// `<=`.
    Lte,
    /// `= ANY`.
    In,
    /// `ILIKE %x%`.
    Contains,
    /// NULL / NOT NULL.
    IsNull,
    /// jsonb `?|`.
    Overlaps,
}

/// Bound or variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterValue {
    /// JSON literal from TOML.
    Literal(Value),
    /// `$user_id`.
    UserId,
    /// `$tenant_id`.
    TenantId,
    /// `$now`.
    Now,
    /// `$user_roles`.
    UserRoles,
}

impl FilterOp {
    fn parse(s: &str) -> Result<Self, RbacError> {
        match s {
            "eq" => Ok(Self::Eq),
            "ne" => Ok(Self::Ne),
            "gt" => Ok(Self::Gt),
            "gte" => Ok(Self::Gte),
            "lt" => Ok(Self::Lt),
            "lte" => Ok(Self::Lte),
            "in" => Ok(Self::In),
            "contains" => Ok(Self::Contains),
            "is_null" => Ok(Self::IsNull),
            "overlaps" => Ok(Self::Overlaps),
            other => Err(RbacError::Op(other.into())),
        }
    }
}

/// Compile a TOML clause.
pub fn compile_clause(field: &str, op: &str, value: Option<&Value>) -> Result<Filter, RbacError> {
    let op = FilterOp::parse(op)?;
    let fv = match value {
        Some(Value::String(s)) if s == "$user_id" => FilterValue::UserId,
        Some(Value::String(s)) if s == "$tenant_id" => FilterValue::TenantId,
        Some(Value::String(s)) if s == "$now" => FilterValue::Now,
        Some(Value::String(s)) if s == "$user_roles" => FilterValue::UserRoles,
        Some(v) => FilterValue::Literal(v.clone()),
        None => FilterValue::Literal(Value::Null),
    };
    Ok(Filter {
        field: field.to_string(),
        op,
        value: fv,
    })
}

/// SQL piece + ordered binds (`$1` local).
#[derive(Debug, Clone)]
pub struct SqlFrag {
    /// Predicate text.
    pub sql: String,
    /// Bind values.
    pub binds: Vec<SqlValue>,
}

/// Bind payload.
#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    /// UUID.
    Uuid(Uuid),
    /// Text.
    Text(String),
    /// Text array (`ANY` / `?|`).
    TextArray(Vec<String>),
    /// JSON.
    Json(Value),
    /// Bool.
    Bool(bool),
}

/// `Unrestricted` / `Deny` / OR of AND-branches.
#[derive(Debug, Clone)]
pub enum RowFilter {
    /// Superadmin or a role with a bare grant.
    Unrestricted,
    /// No matching grant.
    Deny,
    /// `(branch) OR (branch)`.
    Sql(SqlFrag),
}

fn quote_ident(field: &str) -> String {
    format!("\"{}\"", field.replace('"', ""))
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// AND of filters → SQL.
pub fn and_sql(filters: &[Filter], p: &Principal, roles: &[String]) -> SqlFrag {
    let mut parts = Vec::new();
    let mut binds = Vec::new();
    for f in filters {
        let col = quote_ident(&f.field);
        match f.op {
            FilterOp::IsNull => {
                let is_null = !matches!(&f.value, FilterValue::Literal(Value::Bool(false)));
                if is_null {
                    parts.push(format!("{col} IS NULL"));
                } else {
                    parts.push(format!("{col} IS NOT NULL"));
                }
            }
            FilterOp::Contains => {
                let s = resolve_text(&f.value, p, roles);
                binds.push(SqlValue::Text(format!("%{}%", escape_like(&s))));
                let n = binds.len();
                parts.push(format!("{col} ILIKE ${n} ESCAPE '\\'"));
            }
            FilterOp::In => {
                let arr = resolve_text_array(&f.value, p, roles);
                binds.push(SqlValue::TextArray(arr));
                let n = binds.len();
                parts.push(format!("{col} = ANY(${n})"));
            }
            FilterOp::Overlaps => {
                let arr = resolve_text_array(&f.value, p, roles);
                binds.push(SqlValue::TextArray(arr));
                let n = binds.len();
                parts.push(format!("{col} ?| ${n}::text[]"));
            }
            other => {
                binds.push(resolve_sql(&f.value, p, roles));
                let n = binds.len();
                let op = match other {
                    FilterOp::Eq => "=",
                    FilterOp::Ne => "<>",
                    FilterOp::Gt => ">",
                    FilterOp::Gte => ">=",
                    FilterOp::Lt => "<",
                    FilterOp::Lte => "<=",
                    FilterOp::Contains | FilterOp::In | FilterOp::IsNull | FilterOp::Overlaps => {
                        unreachable!("handled above")
                    }
                };
                parts.push(format!("{col} {op} ${n}"));
            }
        }
    }
    let sql = if parts.is_empty() {
        "TRUE".into()
    } else {
        parts.join(" AND ")
    };
    SqlFrag { sql, binds }
}

fn resolve_sql(v: &FilterValue, p: &Principal, roles: &[String]) -> SqlValue {
    match v {
        FilterValue::UserId => SqlValue::Uuid(p.user_id),
        FilterValue::TenantId => SqlValue::Uuid(p.tenant_id),
        FilterValue::Now => SqlValue::Text(time::OffsetDateTime::now_utc().to_string()),
        FilterValue::UserRoles => SqlValue::TextArray(roles.to_vec()),
        FilterValue::Literal(Value::String(s)) => {
            if let Ok(u) = Uuid::parse_str(s) {
                SqlValue::Uuid(u)
            } else {
                SqlValue::Text(s.clone())
            }
        }
        FilterValue::Literal(Value::Bool(b)) => SqlValue::Bool(*b),
        FilterValue::Literal(other) => SqlValue::Json(other.clone()),
    }
}

fn resolve_text(v: &FilterValue, p: &Principal, roles: &[String]) -> String {
    match resolve_sql(v, p, roles) {
        SqlValue::Text(s) => s,
        SqlValue::Uuid(u) => u.to_string(),
        SqlValue::Bool(b) => b.to_string(),
        SqlValue::TextArray(a) => a.join(","),
        SqlValue::Json(j) => j.to_string(),
    }
}

fn resolve_text_array(v: &FilterValue, p: &Principal, roles: &[String]) -> Vec<String> {
    match v {
        FilterValue::UserRoles => roles.to_vec(),
        FilterValue::Literal(Value::Array(items)) => items
            .iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect(),
        other => vec![resolve_text(other, p, roles)],
    }
}

/// Combine OR branches.
pub fn or_sql(branches: Vec<SqlFrag>) -> SqlFrag {
    if branches.is_empty() {
        return SqlFrag {
            sql: "FALSE".into(),
            binds: Vec::new(),
        };
    }
    let mut sql_parts = Vec::new();
    let mut binds = Vec::new();
    for b in branches {
        let mut clause = b.sql;
        for (i, bind) in b.binds.into_iter().enumerate() {
            let old = format!("${}", i + 1);
            binds.push(bind);
            let new = format!("${}", binds.len());
            clause = replace_bind(&clause, &old, &new);
        }
        sql_parts.push(format!("({clause})"));
    }
    SqlFrag {
        sql: sql_parts.join(" OR "),
        binds,
    }
}

fn replace_bind(sql: &str, old: &str, new: &str) -> String {
    // Replace higher numbers first if we ever nested; here old is unique per branch rewrite.
    sql.replace(old, new)
}

/// Evaluate AND filters against a row map (create/update).
pub fn eval_and(
    filters: &[Filter],
    row: &serde_json::Map<String, Value>,
    p: &Principal,
    roles: &[String],
) -> bool {
    filters.iter().all(|f| eval_one(f, row, p, roles))
}

fn eval_one(
    f: &Filter,
    row: &serde_json::Map<String, Value>,
    p: &Principal,
    roles: &[String],
) -> bool {
    let cell = row.get(&f.field).cloned().unwrap_or(Value::Null);
    match f.op {
        FilterOp::IsNull => {
            let want_null = !matches!(&f.value, FilterValue::Literal(Value::Bool(false)));
            cell.is_null() == want_null
        }
        FilterOp::Eq => json_eq(&cell, &resolve_json(&f.value, p, roles)),
        FilterOp::Ne => !json_eq(&cell, &resolve_json(&f.value, p, roles)),
        FilterOp::Contains => cell.as_str().is_some_and(|s| {
            s.to_lowercase()
                .contains(&resolve_text(&f.value, p, roles).to_lowercase())
        }),
        FilterOp::In => {
            let arr = resolve_text_array(&f.value, p, roles);
            match &cell {
                Value::String(s) => arr.iter().any(|x| x == s),
                other => arr.iter().any(|x| other.as_str() == Some(x.as_str())),
            }
        }
        FilterOp::Overlaps => {
            let want = resolve_text_array(&f.value, p, roles);
            let have: Vec<String> = cell
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect();
            want.iter().any(|w| have.contains(w))
        }
        FilterOp::Gt | FilterOp::Gte | FilterOp::Lt | FilterOp::Lte => {
            cmp_ord(&cell, &resolve_json(&f.value, p, roles), f.op)
        }
    }
}

fn resolve_json(v: &FilterValue, p: &Principal, roles: &[String]) -> Value {
    match v {
        FilterValue::UserId => Value::String(p.user_id.to_string()),
        FilterValue::TenantId => Value::String(p.tenant_id.to_string()),
        FilterValue::Now => Value::String(time::OffsetDateTime::now_utc().to_string()),
        FilterValue::UserRoles => Value::Array(roles.iter().cloned().map(Value::String).collect()),
        FilterValue::Literal(x) => x.clone(),
    }
}

fn json_eq(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::String(x), Value::String(y)) => {
            x == y
                || Uuid::parse_str(x)
                    .ok()
                    .zip(Uuid::parse_str(y).ok())
                    .is_some_and(|(l, r)| l == r)
        }
        _ => false,
    }
}

fn cmp_ord(a: &Value, b: &Value, op: FilterOp) -> bool {
    let Some(ord) = partial(a, b) else {
        return false;
    };
    match op {
        FilterOp::Gt => ord.is_gt(),
        FilterOp::Gte => !ord.is_lt(),
        FilterOp::Lt => ord.is_lt(),
        FilterOp::Lte => !ord.is_gt(),
        FilterOp::Eq
        | FilterOp::Ne
        | FilterOp::In
        | FilterOp::Contains
        | FilterOp::IsNull
        | FilterOp::Overlaps => false,
    }
}

fn partial(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x
            .as_f64()
            .and_then(|xf| y.as_f64().and_then(|yf| xf.partial_cmp(&yf))),
        (Value::String(x), Value::String(y)) => Some(x.cmp(y)),
        _ => None,
    }
}

#[cfg(test)]
mod json_eq_tests {
    use super::*;

    #[test]
    fn uuid_string_forms_match() {
        let id = Uuid::nil();
        assert!(json_eq(
            &Value::String(id.to_string()),
            &Value::String(id.simple().to_string())
        ));
    }
}
