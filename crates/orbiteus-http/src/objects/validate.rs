//! Create/update body vs model.

use serde_json::{Map, Value};

use orbiteus_core::FieldError;
use orbiteus_modules::{FieldDef, FieldType, ObjectModel};

use crate::error::ApiError;

const SYSTEM: &[&str] = &[
    "id",
    "tenant_id",
    "created_at",
    "updated_at",
    "created_by",
    "updated_by",
    "active",
    "source_system",
    "source_id",
    "source_synced_at",
    "etag",
];

/// POST: object fields only; required present.
pub fn create_body(model: &ObjectModel, body: &Value) -> Result<Map<String, Value>, ApiError> {
    let obj = as_object(body)?;
    reject_system(obj)?;
    unknown_fields(model, obj)?;
    let mut out = Map::new();
    let mut errors = Vec::new();
    for f in &model.field {
        match obj.get(&f.name) {
            None | Some(Value::Null) => {
                if f.sequence.is_some() {
                    continue;
                }
                if let Some(d) = &f.default {
                    out.insert(f.name.clone(), d.clone());
                } else if f.required {
                    errors.push(FieldError {
                        pointer: format!("/{}", f.name),
                        message: "required".into(),
                    });
                }
            }
            Some(v) => {
                if f.sequence.is_some() {
                    errors.push(FieldError {
                        pointer: format!("/{}", f.name),
                        message: "sequence fields are server-assigned".into(),
                    });
                    continue;
                }
                if f.readonly {
                    errors.push(FieldError {
                        pointer: format!("/{}", f.name),
                        message: "readonly".into(),
                    });
                    continue;
                }
                if let Err(msg) = type_check(f, v) {
                    errors.push(FieldError {
                        pointer: format!("/{}", f.name),
                        message: msg,
                    });
                } else {
                    out.insert(f.name.clone(), v.clone());
                }
            }
        }
    }
    if !errors.is_empty() {
        return Err(ApiError::Validation(errors));
    }
    Ok(out)
}

/// PATCH: subset; readonly forbidden.
pub fn patch_body(model: &ObjectModel, body: &Value) -> Result<Map<String, Value>, ApiError> {
    let obj = as_object(body)?;
    reject_system(obj)?;
    unknown_fields(model, obj)?;
    let mut out = Map::new();
    let mut errors = Vec::new();
    for (k, v) in obj {
        let Some(f) = model.field.iter().find(|f| f.name == *k) else {
            continue;
        };
        if f.readonly || f.sequence.is_some() {
            errors.push(FieldError {
                pointer: format!("/{k}"),
                message: "readonly".into(),
            });
            continue;
        }
        if let Err(msg) = type_check(f, v) {
            errors.push(FieldError {
                pointer: format!("/{k}"),
                message: msg,
            });
        } else {
            out.insert(k.clone(), v.clone());
        }
    }
    if !errors.is_empty() {
        return Err(ApiError::Validation(errors));
    }
    Ok(out)
}

fn as_object(body: &Value) -> Result<&Map<String, Value>, ApiError> {
    body.as_object()
        .ok_or_else(|| ApiError::BadBody("JSON object expected".into()))
}

fn reject_system(obj: &Map<String, Value>) -> Result<(), ApiError> {
    for k in obj.keys() {
        if SYSTEM.contains(&k.as_str()) {
            return Err(ApiError::BadBody(format!(
                "system field `{k}` is not writable"
            )));
        }
    }
    Ok(())
}

fn unknown_fields(model: &ObjectModel, obj: &Map<String, Value>) -> Result<(), ApiError> {
    for k in obj.keys() {
        if !model.field.iter().any(|f| f.name == *k) {
            return Err(ApiError::BadBody(format!("unknown field `{k}`")));
        }
    }
    Ok(())
}

fn type_check(f: &FieldDef, v: &Value) -> Result<(), String> {
    if v.is_null() {
        if f.required {
            return Err("required".into());
        }
        return Ok(());
    }
    match f.ty {
        FieldType::String | FieldType::Text | FieldType::Enum => {
            let Some(s) = v.as_str() else {
                return Err("string expected".into());
            };
            if let Some(max) = f.max_length
                && s.len() > max as usize
            {
                return Err(format!("max_length {max}"));
            }
            if f.ty == FieldType::Enum
                && let Some(vals) = &f.values
                && !vals.iter().any(|x| x == s)
            {
                return Err("not in enum values".into());
            }
            Ok(())
        }
        FieldType::Int => v
            .as_i64()
            .map(|_| ())
            .ok_or_else(|| "integer expected".into()),
        FieldType::Decimal => {
            if v.as_f64().is_some() || v.as_i64().is_some() || v.as_str().is_some() {
                Ok(())
            } else {
                Err("number expected".into())
            }
        }
        FieldType::Bool => v
            .as_bool()
            .map(|_| ())
            .ok_or_else(|| "boolean expected".into()),
        FieldType::Uuid | FieldType::Ref => v
            .as_str()
            .and_then(|s| uuid::Uuid::parse_str(s).ok())
            .map(|_| ())
            .ok_or_else(|| "uuid expected".into()),
        FieldType::Date | FieldType::Datetime => v
            .as_str()
            .map(|_| ())
            .ok_or_else(|| "string datetime expected".into()),
        FieldType::Json => Ok(()),
    }
}

/// Redact `sensitive` fields at any object depth.
pub fn redact_diff(model: &ObjectModel, diff: Value) -> Value {
    let names: Vec<&str> = model
        .field
        .iter()
        .filter(|f| f.sensitive)
        .map(|f| f.name.as_str())
        .collect();
    redact_names(diff, &names)
}

fn redact_names(value: Value, names: &[&str]) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if names.contains(&k.as_str()) {
                    out.insert(k, Value::String("***".into()));
                } else {
                    out.insert(k, redact_names(v, names));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => {
            Value::Array(items.into_iter().map(|v| redact_names(v, names)).collect())
        }
        other => other,
    }
}

pub fn sql_type(ty: FieldType) -> orbiteus_store::objects::SqlType {
    use orbiteus_store::objects::SqlType;
    match ty {
        FieldType::String | FieldType::Text | FieldType::Enum => SqlType::Text,
        FieldType::Int => SqlType::Int,
        FieldType::Decimal => SqlType::Numeric,
        FieldType::Bool => SqlType::Bool,
        FieldType::Date => SqlType::Date,
        FieldType::Datetime => SqlType::Ts,
        FieldType::Uuid | FieldType::Ref => SqlType::Uuid,
        FieldType::Json => SqlType::Json,
    }
}

pub fn write_cols(
    model: &ObjectModel,
    fields: &Map<String, Value>,
) -> Vec<orbiteus_store::objects::WriteCol> {
    fields
        .iter()
        .filter_map(|(name, value)| {
            let f = model.field.iter().find(|f| f.name == *name)?;
            Some(orbiteus_store::objects::WriteCol {
                name: name.clone(),
                sql: sql_type(f.ty),
                value: value.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod redact_tests {
    use super::*;
    use orbiteus_modules::ObjectModel;

    #[test]
    fn nested_sensitive_is_stars() {
        let model = ObjectModel {
            object: "item".into(),
            label: "Item".into(),
            description: String::new(),
            title_field: "number".into(),
            default_sort: "-created_at".into(),
            ai_visible: true,
            embed_fields: vec![],
            portal: false,
            restricted_egress: false,
            index_for_grouping: vec![],
            field: vec![FieldDef {
                name: "notes".into(),
                ty: FieldType::String,
                label: String::new(),
                description: String::new(),
                required: false,
                unique: false,
                default: None,
                max_length: None,
                values: None,
                ref_target: None,
                searchable: false,
                sensitive: true,
                readonly: false,
                sequence: None,
                portal_visible: false,
            }],
        };
        let diff = serde_json::json!({"new": {"notes": "secret", "number": "A"}});
        let out = redact_diff(&model, diff);
        assert_eq!(out["new"]["notes"], "***");
        assert_eq!(out["new"]["number"], "A");
    }
}
