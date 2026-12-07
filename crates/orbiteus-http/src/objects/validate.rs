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
        if f.readonly {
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

/// Redact sensitive keys in an audit diff object.
pub fn redact_diff(model: &ObjectModel, mut diff: Value) -> Value {
    let sensitive: Vec<&str> = model
        .field
        .iter()
        .filter(|f| f.sensitive)
        .map(|f| f.name.as_str())
        .collect();
    if let Value::Object(map) = &mut diff {
        for k in sensitive {
            if map.contains_key(k) {
                map.insert(k.to_string(), Value::String("***".into()));
            }
        }
    }
    diff
}
