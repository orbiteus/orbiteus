//! `$input.x` substitution in handler params.

use serde_json::Value;

/// Replace `$input.<field>` strings (recursive).
pub fn subst(value: &Value, input: &Value) -> Value {
    match value {
        Value::String(s) => {
            if let Some(rest) = s.strip_prefix("$input.") {
                input.get(rest).cloned().unwrap_or(Value::Null)
            } else {
                Value::String(s.clone())
            }
        }
        Value::Array(items) => Value::Array(items.iter().map(|v| subst(v, input)).collect()),
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                out.insert(k.clone(), subst(v, input));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn replaces_input_field() {
        let params = json!([{"field": "number", "op": "eq", "value": "$input.number"}]);
        let out = subst(&params, &json!({"number": "A-1"}));
        assert_eq!(out[0]["value"], "A-1");
    }
}
