//! `builtin:connector_call`.

use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::ActionError;
use crate::invoke::InvokeContext;
use orbiteus_store::PgTransaction;

/// Sync call or enqueue `connector.call`.
pub async fn run(
    tx: &mut PgTransaction<'_>,
    ctx: &InvokeContext<'_>,
    params: &Value,
    input: &Value,
    run_id: Uuid,
) -> Result<Value, ActionError> {
    let connector_type = params
        .get("connector_type")
        .and_then(Value::as_str)
        .ok_or_else(|| ActionError::Internal("connector_type required".into()))?;
    let operation = params
        .get("operation")
        .and_then(Value::as_str)
        .ok_or_else(|| ActionError::Internal("operation required".into()))?;
    let mode = params.get("mode").and_then(Value::as_str).unwrap_or("sync");
    let instance_name = input
        .get("connector_instance")
        .and_then(Value::as_str)
        .or_else(|| params.get("connector_instance").and_then(Value::as_str));
    match mode {
        "async" => {
            let payload = json!({
                "connector_type": connector_type,
                "operation": operation,
                "input": input,
                "connector_instance": instance_name,
            });
            orbiteus_store::enqueue(
                tx,
                ctx.principal.tenant_id,
                "connector.call",
                payload,
                Some(run_id),
            )
            .await
            .map_err(|e| ActionError::Internal(e.to_string()))?;
            Ok(json!({ "queued": true }))
        }
        "sync" => {
            let timeout = params
                .get("timeout_ms")
                .and_then(Value::as_u64)
                .map(std::time::Duration::from_millis)
                .unwrap_or(std::time::Duration::from_secs(10));
            let work = orbiteus_connectors::execute_call(
                ctx.pool,
                ctx.cfg,
                ctx.connectors,
                ctx.http,
                ctx.principal.tenant_id,
                connector_type,
                instance_name,
                operation,
                input.clone(),
                &ctx.principal.request_id,
            );
            let out = match tokio::time::timeout(timeout, work).await {
                Ok(Ok(v)) => v,
                Ok(Err(e)) => return Err(ActionError::Internal(e.to_string())),
                Err(_) => return Err(ActionError::Timeout),
            };
            Ok(out)
        }
        other => Err(ActionError::Internal(format!("mode `{other}`"))),
    }
}
