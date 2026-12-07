//! RFC 9457 `application/problem+json` (D7).

use serde::{Deserialize, Serialize};

/// One field error inside a validation problem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldError {
    /// JSON Pointer into the request body (or `/input/...` for actions).
    pub pointer: String,
    /// Human-readable reason for this pointer.
    pub message: String,
}

/// RFC 9457 problem details plus Orbiteus `code` and `request_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// URL identifying the problem type.
    #[serde(rename = "type")]
    pub type_url: String,
    /// Short, stable English title.
    pub title: String,
    /// HTTP status.
    pub status: u16,
    /// Machine identifier; clients switch on this.
    pub code: String,
    /// Human-readable explanation.
    pub detail: String,
    /// Correlation id for logs.
    pub request_id: String,
    /// Present only for validation problems.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<FieldError>,
    /// Confirmation flow (`action.confirmation_required`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    /// One-time confirm token (`cfm_…`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm_token: Option<String>,
    /// Short human summary for the confirm dialog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

impl Problem {
    /// Build a problem whose `type` is `https://orbiteus.dev/problems/{code}`.
    pub fn new(
        code: impl Into<String>,
        title: impl Into<String>,
        status: u16,
        detail: impl Into<String>,
        request_id: impl Into<String>,
    ) -> Self {
        let code = code.into();
        Self {
            type_url: format!("https://orbiteus.dev/problems/{code}"),
            title: title.into(),
            status,
            code,
            detail: detail.into(),
            request_id: request_id.into(),
            errors: Vec::new(),
            run_id: None,
            confirm_token: None,
            summary: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn json_matches_chapter_29_example() {
        let problem = Problem {
            type_url: "https://orbiteus.dev/problems/validation.failed".into(),
            title: "Validation failed".into(),
            status: 422,
            code: "validation.failed".into(),
            detail: "2 fields are invalid.".into(),
            request_id: "0193a8f0-…".into(),
            run_id: None,
            confirm_token: None,
            summary: None,
            errors: vec![
                FieldError {
                    pointer: "/number".into(),
                    message: "is required".into(),
                },
                FieldError {
                    pointer: "/status".into(),
                    message: "must be one of: expected, received, closed".into(),
                },
            ],
        };
        let value = serde_json::to_value(&problem).expect("json");
        let expected: Value = json!({
            "type": "https://orbiteus.dev/problems/validation.failed",
            "title": "Validation failed",
            "status": 422,
            "code": "validation.failed",
            "detail": "2 fields are invalid.",
            "request_id": "0193a8f0-…",
            "errors": [
                { "pointer": "/number", "message": "is required" },
                { "pointer": "/status", "message": "must be one of: expected, received, closed" }
            ]
        });
        assert_eq!(value, expected);
    }
}
