//! Redis realtime channel names and JSON payloads (chapter 23).

use serde_json::{Value, json};
use uuid::Uuid;

use crate::ids::new_id;
use crate::time::{format_rfc3339, now_utc};

/// Pub/sub channel for one tenant.
pub fn channel(tenant_id: Uuid) -> String {
    format!("orb:rt:{tenant_id}")
}

/// Pattern each replica subscribes to.
pub const CHANNEL_PATTERN: &str = "orb:rt:*";

/// Coalesce key: at most one `object:` event per object per 5 s (sync).
pub fn coalesce_key(tenant_id: Uuid, object: &str) -> String {
    format!("orb:rt:coal:{tenant_id}:{object}")
}

/// Envelope published on `orb:rt:<tenant>`.
pub fn object_envelope(tenant_id: Uuid, object: &str, record_id: Option<Uuid>, op: &str) -> Value {
    let event = match op {
        "create" => "object.created",
        "delete" => "object.deleted",
        _ => "object.updated",
    };
    let at = format_rfc3339(now_utc()).unwrap_or_else(|_| "1970-01-01T00:00:00Z".into());
    let mut data = json!({
        "tenant_id": tenant_id,
        "event": event,
        "sse_id": new_id(),
        "object": object,
        "op": op,
        "at": at,
    });
    if let Some(id) = record_id {
        data["record_id"] = json!(id);
    }
    data
}

/// Agent-run status envelope.
pub fn agent_run_envelope(tenant_id: Uuid, run_id: Uuid, status: &str) -> Value {
    agent_run_event(tenant_id, run_id, status, json!({}))
}

/// Agent-run envelope plus delta fields (`kind`, `text`, `code`, …).
pub fn agent_run_event(tenant_id: Uuid, run_id: Uuid, status: &str, extra: Value) -> Value {
    let at = format_rfc3339(now_utc()).unwrap_or_else(|_| "1970-01-01T00:00:00Z".into());
    let mut data = json!({
        "tenant_id": tenant_id,
        "event": "agent-run.updated",
        "sse_id": new_id(),
        "run_id": run_id,
        "status": status,
        "at": at,
    });
    if let Some(obj) = extra.as_object() {
        for (k, v) in obj {
            if k == "tenant_id" || k == "event" || k == "sse_id" || k == "run_id" {
                continue;
            }
            data[k] = v.clone();
        }
    }
    data
}

/// Action-run status envelope.
pub fn action_run_envelope(tenant_id: Uuid, run_id: Uuid, status: &str) -> Value {
    let at = format_rfc3339(now_utc()).unwrap_or_else(|_| "1970-01-01T00:00:00Z".into());
    json!({
        "tenant_id": tenant_id,
        "event": "action-run.updated",
        "sse_id": new_id(),
        "run_id": run_id,
        "status": status,
        "at": at,
    })
}

/// JSON string for `PUBLISH`.
pub fn encode(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_and_object_payload() {
        let t = Uuid::nil();
        assert_eq!(channel(t), "orb:rt:00000000-0000-0000-0000-000000000000");
        let v = object_envelope(t, "okmod.item", Some(t), "update");
        assert_eq!(v["event"], "object.updated");
        assert_eq!(v["object"], "okmod.item");
        assert_eq!(v["op"], "update");
    }
}
