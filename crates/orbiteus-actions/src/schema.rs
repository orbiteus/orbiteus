//! JSON Schema (draft 2020-12) for action input / output.

use orbiteus_core::FieldError;
use serde_json::Value;

use crate::error::ActionError;

/// Validate `instance` against `schema`.
pub fn validate(schema: &Value, instance: &Value) -> Result<(), ActionError> {
    let validator =
        jsonschema::validator_for(schema).map_err(|e| ActionError::Internal(e.to_string()))?;
    let mut errors = Vec::new();
    for err in validator.iter_errors(instance) {
        let pointer = err.instance_path().to_string();
        let pointer = if pointer.is_empty() {
            "/".into()
        } else if pointer.starts_with('/') {
            pointer
        } else {
            format!("/{pointer}")
        };
        errors.push(FieldError {
            pointer,
            message: err.to_string(),
        });
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ActionError::Validation(errors))
    }
}
