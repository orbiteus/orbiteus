//! RBAC `Scope` → store `ScopeSql`.

use orbiteus_core::Principal;
use orbiteus_rbac::{Filter, FilterOp, FilterValue, Scope};
use orbiteus_store::objects::{Cell, Clause, Cmp, ScopeSql};
use serde_json::Value;
use uuid::Uuid;

/// Compile row visibility for SQL.
pub fn to_sql(scope: Scope, principal: &Principal, roles: &[String]) -> ScopeSql {
    match scope {
        Scope::Unrestricted => ScopeSql {
            deny: false,
            branches: None,
        },
        Scope::Deny => ScopeSql {
            deny: true,
            branches: None,
        },
        Scope::Restricted(branches) => ScopeSql {
            deny: false,
            branches: Some(
                branches
                    .into_iter()
                    .map(|fs| {
                        fs.into_iter()
                            .filter_map(|f| clause(f, principal, roles))
                            .collect()
                    })
                    .collect(),
            ),
        },
    }
}

fn clause(f: Filter, p: &Principal, roles: &[String]) -> Option<Clause> {
    let op = match f.op {
        FilterOp::Eq => Cmp::Eq,
        FilterOp::Ne => Cmp::Ne,
        FilterOp::Gt => Cmp::Gt,
        FilterOp::Gte => Cmp::Gte,
        FilterOp::Lt => Cmp::Lt,
        FilterOp::Lte => Cmp::Lte,
        FilterOp::In => Cmp::In,
        FilterOp::Contains => Cmp::Contains,
        FilterOp::IsNull => {
            let is_null = !matches!(&f.value, FilterValue::Literal(Value::Bool(false)));
            return Some(Clause {
                column: f.field,
                op: if is_null { Cmp::IsNull } else { Cmp::IsNotNull },
                value: Cell::Null,
            });
        }
        FilterOp::Overlaps => Cmp::Overlaps,
    };
    Some(Clause {
        column: f.field,
        op,
        value: cell(&f.value, p, roles),
    })
}

fn cell(v: &FilterValue, p: &Principal, roles: &[String]) -> Cell {
    match v {
        FilterValue::UserId => Cell::Uuid(p.user_id),
        FilterValue::TenantId => Cell::Uuid(p.tenant_id),
        FilterValue::Now => Cell::Ts(time::OffsetDateTime::now_utc()),
        FilterValue::UserRoles => Cell::Texts(roles.to_vec()),
        FilterValue::Literal(Value::String(s)) => {
            if let Ok(u) = Uuid::parse_str(s) {
                Cell::Uuid(u)
            } else {
                Cell::Text(s.clone())
            }
        }
        FilterValue::Literal(Value::Bool(b)) => Cell::Bool(*b),
        FilterValue::Literal(Value::Number(n)) => n
            .as_i64()
            .map(Cell::I64)
            .unwrap_or_else(|| Cell::Text(n.to_string())),
        FilterValue::Literal(Value::Array(a)) => Cell::Texts(
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect(),
        ),
        FilterValue::Literal(other) => Cell::Json(other.clone()),
    }
}
