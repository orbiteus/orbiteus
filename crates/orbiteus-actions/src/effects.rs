//! Apply action effects in the caller's transaction (chapter 24).

use serde_json::{Value, json};
use uuid::Uuid;

use crate::builtin::{self, Ctx};
use crate::error::ActionError;
use orbiteus_store::PgTransaction;

/// Apply effects; `true` if any outbox row was enqueued (`queued` run).
pub async fn apply(
    tx: &mut PgTransaction<'_>,
    ctx: &Ctx<'_>,
    registry: &orbiteus_modules::ModuleRegistry,
    action_id: &str,
    run_id: Uuid,
    effects: &[Value],
) -> Result<bool, ActionError> {
    let mut queued = false;
    for raw in effects {
        let ty = raw
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| ActionError::Internal("effect missing type".into()))?;
        match ty {
            "mail.send" => {
                let to = raw.get("to").cloned().unwrap_or(json!([]));
                let payload = json!({
                    "to": to,
                    "subject": raw.get("subject").and_then(Value::as_str).unwrap_or(""),
                    "text": raw.get("text").and_then(Value::as_str).unwrap_or(""),
                    "html": raw.get("html"),
                });
                orbiteus_store::enqueue(
                    tx,
                    ctx.principal.tenant_id,
                    "mail.send",
                    payload,
                    Some(run_id),
                )
                .await
                .map_err(|e| ActionError::Internal(e.to_string()))?;
                queued = true;
            }
            "connector.call" => {
                orbiteus_store::enqueue(
                    tx,
                    ctx.principal.tenant_id,
                    "connector.call",
                    raw.clone(),
                    Some(run_id),
                )
                .await
                .map_err(|e| ActionError::Internal(e.to_string()))?;
                queued = true;
            }
            "object.create" => {
                let object = raw
                    .get("object")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ActionError::Internal("object.create needs object".into()))?;
                let values = raw.get("values").cloned().unwrap_or(json!({}));
                builtin::create(tx, ctx, registry, object, action_id, &json!({}), &values).await?;
            }
            "object.update" => {
                let object = raw
                    .get("object")
                    .and_then(Value::as_str)
                    .ok_or_else(|| ActionError::Internal("object.update needs object".into()))?;
                let id = raw.get("id").cloned().unwrap_or(Value::Null);
                let patch = raw.get("patch").cloned().unwrap_or(json!({}));
                let input = json!({ "id": id, "patch": patch });
                builtin::update(tx, ctx, registry, object, action_id, &input).await?;
            }
            other => {
                return Err(ActionError::Internal(format!(
                    "unknown effect type `{other}`"
                )));
            }
        }
    }
    Ok(queued)
}
