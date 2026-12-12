//! List query parser (chapter 19).

use std::collections::HashMap;

use orbiteus_modules::{FieldDef, FieldType, ObjectModel};
use orbiteus_store::objects::{Cell, Clause, Cmp, CountMode, SortSpec};

use crate::error::ApiError;

const SYSTEM: &[&str] = &[
    "id",
    "created_at",
    "updated_at",
    "created_by",
    "updated_by",
    "active",
    "source_system",
    "source_id",
    "source_synced_at",
];

/// Parsed list query.
pub struct ParsedList {
    /// AND filters.
    pub filters: Vec<Clause>,
    /// Search.
    pub q: Option<(Vec<String>, String)>,
    /// Active filter (`None` = default true).
    pub active: Option<bool>,
    /// Sort.
    pub sort: Vec<SortSpec>,
    /// Page size.
    pub limit: i64,
    /// Skip.
    pub offset: i64,
    /// Count mode.
    pub count: CountMode,
    /// Ref fields to expand.
    pub expand: Vec<String>,
}

fn field_map(model: &ObjectModel) -> HashMap<&str, &FieldDef> {
    model.field.iter().map(|f| (f.name.as_str(), f)).collect()
}

fn ty_of(name: &str, fields: &HashMap<&str, &FieldDef>) -> Result<FieldType, ApiError> {
    if let Some(f) = fields.get(name) {
        return Ok(f.ty);
    }
    match name {
        "id" | "created_by" | "updated_by" => Ok(FieldType::Uuid),
        "created_at" | "updated_at" | "source_synced_at" => Ok(FieldType::Datetime),
        "active" => Ok(FieldType::Bool),
        "source_system" | "source_id" => Ok(FieldType::String),
        _ => Err(ApiError::Query(format!("unknown field `{name}`"))),
    }
}

fn known(name: &str, fields: &HashMap<&str, &FieldDef>) -> bool {
    fields.contains_key(name) || SYSTEM.contains(&name)
}

/// Parse `?a=1&b__gt=2`.
pub fn parse(model: &ObjectModel, pairs: &[(String, String)]) -> Result<ParsedList, ApiError> {
    let fields = field_map(model);
    let mut filters = Vec::new();
    let mut q_text: Option<String> = None;
    let mut active = Some(true);
    let mut sort_raw: Option<String> = None;
    let mut limit = 50i64;
    let mut offset = 0i64;
    let mut count = CountMode::Capped;
    let mut count_explicit = false;
    let mut expand = Vec::new();
    for (k, v) in pairs {
        let v = v.as_str();
        match k.as_str() {
            "q" => q_text = Some(v.to_string()),
            "expand" => {
                expand = v
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            "sort" => sort_raw = Some(v.to_string()),
            "limit" => {
                limit = v
                    .parse()
                    .map_err(|_| ApiError::Query("limit is not an integer".into()))?;
                if !(1..=500).contains(&limit) {
                    return Err(ApiError::Query("limit must be 1..=500".into()));
                }
            }
            "offset" => {
                offset = v
                    .parse()
                    .map_err(|_| ApiError::Query("offset is not an integer".into()))?;
                if !(0..=10_000).contains(&offset) {
                    return Err(ApiError::Query("offset must be 0..=10000".into()));
                }
            }
            "count" => {
                count_explicit = true;
                count = match v {
                    "exact" => CountMode::Exact,
                    "capped" => CountMode::Capped,
                    "none" => CountMode::None,
                    _ => return Err(ApiError::Query("count must be exact|capped|none".into())),
                };
            }
            "active" => {
                active = match v {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => return Err(ApiError::Query("active must be true or false".into())),
                };
            }
            other => {
                let (name, op) = split_op(other)?;
                if name == "tenant_id" || !orbiteus_store::objects::ident_ok(name) {
                    return Err(ApiError::Query(format!("unknown field `{name}`")));
                }
                if !known(name, &fields) {
                    return Err(ApiError::Query(format!("unknown field `{name}`")));
                }
                let ty = ty_of(name, &fields)?;
                filters.push(clause(name, op, v, ty)?);
            }
        }
    }
    let q = if let Some(text) = q_text {
        let cols: Vec<String> = model
            .field
            .iter()
            .filter(|f| f.searchable)
            .map(|f| f.name.clone())
            .collect();
        Some((cols, text))
    } else {
        None
    };
    let mut sort = parse_sort(model, &fields, sort_raw.as_deref())?;
    let point_lookup = limit == 1
        && offset == 0
        && q.is_none()
        && filters
            .iter()
            .all(|c| matches!(c.op, Cmp::Eq | Cmp::In | Cmp::IsNull | Cmp::IsNotNull));
    if point_lookup && sort_raw.is_none() {
        sort.clear();
    }
    if point_lookup && !count_explicit {
        count = CountMode::None;
    }
    if q.is_some() && !count_explicit {
        count = CountMode::None;
    }
    Ok(ParsedList {
        filters,
        q,
        active,
        sort,
        limit,
        offset,
        count,
        expand,
    })
}

fn split_op(raw: &str) -> Result<(&str, &'static str), ApiError> {
    if let Some((n, op)) = raw.split_once("__") {
        let op = match op {
            "ne" => "ne",
            "gt" => "gt",
            "gte" => "gte",
            "lt" => "lt",
            "lte" => "lte",
            "in" => "in",
            "contains" => "contains",
            "startswith" => "startswith",
            "isnull" => "isnull",
            _ => return Err(ApiError::Query(format!("unsupported operator `{op}`"))),
        };
        Ok((n, op))
    } else {
        Ok((raw, "eq"))
    }
}

fn clause(name: &str, op: &str, raw: &str, ty: FieldType) -> Result<Clause, ApiError> {
    if op == "isnull" {
        let is_null = match raw {
            "true" => true,
            "false" => false,
            _ => return Err(ApiError::Query("isnull must be true or false".into())),
        };
        return Ok(Clause {
            column: name.into(),
            op: if is_null { Cmp::IsNull } else { Cmp::IsNotNull },
            value: Cell::Null,
        });
    }
    if matches!(op, "contains" | "startswith")
        && !matches!(ty, FieldType::String | FieldType::Text | FieldType::Enum)
    {
        return Err(ApiError::Query(format!(
            "`{op}` is not valid for field `{name}`"
        )));
    }
    if matches!(op, "gt" | "gte" | "lt" | "lte")
        && !matches!(
            ty,
            FieldType::Int | FieldType::Decimal | FieldType::Date | FieldType::Datetime
        )
    {
        return Err(ApiError::Query(format!(
            "`{op}` is not valid for field `{name}`"
        )));
    }
    let cmp = match op {
        "eq" => Cmp::Eq,
        "ne" => Cmp::Ne,
        "gt" => Cmp::Gt,
        "gte" => Cmp::Gte,
        "lt" => Cmp::Lt,
        "lte" => Cmp::Lte,
        "contains" => Cmp::Contains,
        "startswith" => Cmp::StartsWith,
        "in" => Cmp::In,
        _ => return Err(ApiError::Query(format!("unsupported operator `{op}`"))),
    };
    if op == "in" {
        let parts: Vec<String> = raw
            .split(',')
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() > 500 {
            return Err(ApiError::Query("__in has a maximum of 500 values".into()));
        }
        return Ok(Clause {
            column: name.into(),
            op: cmp,
            value: Cell::Texts(parts),
        });
    }
    Ok(Clause {
        column: name.into(),
        op: cmp,
        value: cell_from_raw(raw, ty)?,
    })
}

fn parse_iso_date_cell(raw: &str) -> Result<Cell, ApiError> {
    let mut it = raw.split('-');
    let y = it
        .next()
        .and_then(|p| p.parse::<i32>().ok())
        .ok_or_else(|| ApiError::Query("date expected YYYY-MM-DD".into()))?;
    let m = it
        .next()
        .and_then(|p| p.parse::<u8>().ok())
        .ok_or_else(|| ApiError::Query("date expected YYYY-MM-DD".into()))?;
    let d = it
        .next()
        .and_then(|p| p.parse::<u8>().ok())
        .ok_or_else(|| ApiError::Query("date expected YYYY-MM-DD".into()))?;
    if it.next().is_some() {
        return Err(ApiError::Query("date expected YYYY-MM-DD".into()));
    }
    let month =
        time::Month::try_from(m).map_err(|_| ApiError::Query("date expected YYYY-MM-DD".into()))?;
    time::Date::from_calendar_date(y, month, d)
        .map(Cell::Date)
        .map_err(|_| ApiError::Query("date expected YYYY-MM-DD".into()))
}

fn cell_from_raw(raw: &str, ty: FieldType) -> Result<Cell, ApiError> {
    match ty {
        FieldType::Bool => match raw {
            "true" => Ok(Cell::Bool(true)),
            "false" => Ok(Cell::Bool(false)),
            _ => Err(ApiError::Query("boolean must be true or false".into())),
        },
        FieldType::Int => raw
            .parse::<i64>()
            .map(Cell::I64)
            .map_err(|_| ApiError::Query("integer expected".into())),
        FieldType::Uuid | FieldType::Ref => raw
            .parse()
            .map(Cell::Uuid)
            .map_err(|_| ApiError::Query("uuid expected".into())),
        FieldType::Json => serde_json::from_str(raw)
            .map(Cell::Json)
            .map_err(|_| ApiError::Query("json expected".into())),
        FieldType::Datetime => {
            time::OffsetDateTime::parse(raw, &time::format_description::well_known::Rfc3339)
                .map(Cell::Ts)
                .map_err(|_| ApiError::Query("RFC3339 datetime expected".into()))
        }
        FieldType::Date => parse_iso_date_cell(raw),
        FieldType::String | FieldType::Text | FieldType::Enum | FieldType::Decimal => {
            Ok(Cell::Text(raw.into()))
        }
    }
}

fn parse_sort(
    model: &ObjectModel,
    fields: &HashMap<&str, &FieldDef>,
    raw: Option<&str>,
) -> Result<Vec<SortSpec>, ApiError> {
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
        if !orbiteus_store::objects::ident_ok(name) || !known(name, fields) {
            return Err(ApiError::Query(format!("unknown sort field `{name}`")));
        }
        out.push(SortSpec {
            column: name.into(),
            desc,
        });
    }
    if out.is_empty() {
        out.push(SortSpec {
            column: "created_at".into(),
            desc: true,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn partner() -> ObjectModel {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../modules/base/model/partner.toml");
        let t = std::fs::read_to_string(path).expect("partner.toml");
        toml::from_str(&t).expect("parse")
    }

    #[test]
    fn default_count_is_capped() {
        let p = parse(&partner(), &[]).expect("parse");
        assert!(matches!(p.count, CountMode::Capped));
        assert!(!p.sort.is_empty());
    }

    #[test]
    fn q_search_skips_count_unless_explicit() {
        let p = parse(&partner(), &[("q".into(), "acme".into())]).expect("parse");
        assert!(matches!(p.count, CountMode::None));
        let p = parse(
            &partner(),
            &[
                ("q".into(), "acme".into()),
                ("count".into(), "capped".into()),
            ],
        )
        .expect("parse");
        assert!(matches!(p.count, CountMode::Capped));
    }

    #[test]
    fn equality_limit_one_skips_sort_and_count() {
        let p = parse(
            &partner(),
            &[
                ("tax_id".into(), "PL1".into()),
                ("limit".into(), "1".into()),
            ],
        )
        .expect("parse");
        assert!(p.sort.is_empty());
        assert!(matches!(p.count, CountMode::None));
    }

    #[test]
    fn explicit_sort_kept_on_lookup() {
        let p = parse(
            &partner(),
            &[
                ("tax_id".into(), "PL1".into()),
                ("limit".into(), "1".into()),
                ("sort".into(), "name".into()),
                ("count".into(), "exact".into()),
            ],
        )
        .expect("parse");
        assert_eq!(p.sort.len(), 1);
        assert!(matches!(p.count, CountMode::Exact));
    }
}
