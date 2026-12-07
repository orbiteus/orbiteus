//! Object field writes for builtin create/update.

use orbiteus_core::FieldError;
use orbiteus_modules::{FieldDef, FieldType, ObjectModel};
use orbiteus_store::objects::{SqlType, WriteCol};
use serde_json::{Map, Value};

use crate::error::ActionError;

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

fn sql_type(ty: FieldType) -> SqlType {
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

/// Merge `defaults` then `input` into writable columns.
pub fn create_cols(
    model: &ObjectModel,
    defaults: &Value,
    input: &Value,
) -> Result<Vec<WriteCol>, ActionError> {
    let mut merged = Map::new();
    if let Some(d) = defaults.as_object() {
        for (k, v) in d {
            merged.insert(k.clone(), v.clone());
        }
    }
    let obj = input
        .as_object()
        .ok_or_else(|| ActionError::Internal("create input must be object".into()))?;
    for (k, v) in obj {
        merged.insert(k.clone(), v.clone());
    }
    fields_to_cols(model, &merged, true)
}

/// Patch fields only.
pub fn patch_cols(model: &ObjectModel, patch: &Value) -> Result<Vec<WriteCol>, ActionError> {
    let obj = patch
        .as_object()
        .ok_or_else(|| ActionError::Internal("patch must be object".into()))?;
    fields_to_cols(model, obj, false)
}

fn fields_to_cols(
    model: &ObjectModel,
    obj: &Map<String, Value>,
    require: bool,
) -> Result<Vec<WriteCol>, ActionError> {
    let mut errors = Vec::new();
    for k in obj.keys() {
        if SYSTEM.contains(&k.as_str()) {
            errors.push(FieldError {
                pointer: format!("/{k}"),
                message: "system field".into(),
            });
        } else if !model.field.iter().any(|f| f.name == *k) {
            errors.push(FieldError {
                pointer: format!("/{k}"),
                message: "unknown field".into(),
            });
        }
    }
    let mut cols = Vec::new();
    for f in &model.field {
        match obj.get(&f.name) {
            None | Some(Value::Null) => {
                if require && f.required && f.default.is_none() {
                    errors.push(FieldError {
                        pointer: format!("/{}", f.name),
                        message: "required".into(),
                    });
                }
            }
            Some(v) => {
                if let Err(msg) = type_check(f, v) {
                    errors.push(FieldError {
                        pointer: format!("/{}", f.name),
                        message: msg,
                    });
                } else {
                    cols.push(WriteCol {
                        name: f.name.clone(),
                        sql: sql_type(f.ty),
                        value: v.clone(),
                    });
                }
            }
        }
    }
    if !errors.is_empty() {
        return Err(ActionError::Validation(errors));
    }
    Ok(cols)
}
