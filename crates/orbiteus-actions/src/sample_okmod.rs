//! Fixture `okmod` `module:` handlers compiled into the kernel (T15).

use async_trait::async_trait;
use serde_json::json;

use crate::error::ActionError;
use crate::handlers::{HandlerResult, ModuleCall, ModuleFn};
use orbiteus_store::PgTransaction;

/// `{ pong: true }`.
pub struct Ping;

#[async_trait]
impl ModuleFn for Ping {
    async fn invoke(
        &self,
        _tx: &mut PgTransaction<'_>,
        call: ModuleCall<'_>,
    ) -> Result<HandlerResult, ActionError> {
        Ok(HandlerResult {
            output: json!({
                "pong": true,
                "llm_provider": call.llm.and_then(|v| v.get("provider")).cloned(),
            }),
            effects: Vec::new(),
        })
    }
}

/// Enqueue `mail.send` from `input.to`.
pub struct EmitMail;

#[async_trait]
impl ModuleFn for EmitMail {
    async fn invoke(
        &self,
        _tx: &mut PgTransaction<'_>,
        call: ModuleCall<'_>,
    ) -> Result<HandlerResult, ActionError> {
        let to = call.input.get("to").cloned().unwrap_or(json!([]));
        Ok(HandlerResult {
            output: json!({ "queued": true }),
            effects: vec![json!({
                "type": "mail.send",
                "to": to,
                "subject": "okmod",
                "text": "effect",
            })],
        })
    }
}

/// Create then unknown effect — whole tx must roll back (test 24.6).
pub struct AtomicFail;

#[async_trait]
impl ModuleFn for AtomicFail {
    async fn invoke(
        &self,
        _tx: &mut PgTransaction<'_>,
        call: ModuleCall<'_>,
    ) -> Result<HandlerResult, ActionError> {
        let number = call
            .input
            .get("number")
            .cloned()
            .unwrap_or(json!("ROLL-ME"));
        Ok(HandlerResult {
            output: json!({ "ok": false }),
            effects: vec![
                json!({
                    "type": "object.create",
                    "object": "okmod.item",
                    "values": { "number": number },
                }),
                json!({ "type": "not.a.real.effect" }),
            ],
        })
    }
}
