//! Product handler `module:inbound.draft_return_proposals`.

use async_trait::async_trait;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::error::ActionError;
use crate::handlers::{HandlerResult, ModuleCall, ModuleFn};
use orbiteus_store::PgTransaction;

/// Groups open shortages on a delivery by supplier and marks them proposed.
pub struct DraftReturnProposals;

#[async_trait]
impl ModuleFn for DraftReturnProposals {
    async fn invoke(
        &self,
        tx: &mut PgTransaction<'_>,
        call: ModuleCall<'_>,
    ) -> Result<HandlerResult, ActionError> {
        let delivery_id = call
            .input
            .get("delivery_id")
            .and_then(|v| v.as_str())
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| ActionError::Internal("delivery_id".into()))?;
        let rows = sqlx::query(
            r#"
            SELECT supplier_id, sku, missing_qty::text AS missing_qty
            FROM m_inbound_shortage
            WHERE tenant_id = $1 AND delivery_id = $2 AND active = true AND return_status = 'none'
            ORDER BY supplier_id, sku
            "#,
        )
        .bind(call.principal.tenant_id)
        .bind(delivery_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
        if rows.is_empty() {
            return Err(ActionError::Domain {
                code: "inbound.no_shortages".into(),
                message: "No open shortages on this delivery.".into(),
            });
        }
        let mut proposals: Vec<serde_json::Value> = Vec::new();
        let mut current: Option<Uuid> = None;
        let mut lines: Vec<serde_json::Value> = Vec::new();
        for row in &rows {
            let sid: Uuid = row
                .try_get("supplier_id")
                .map_err(|e| ActionError::Internal(e.to_string()))?;
            let sku: String = row
                .try_get("sku")
                .map_err(|e| ActionError::Internal(e.to_string()))?;
            let qty: String = row
                .try_get("missing_qty")
                .map_err(|e| ActionError::Internal(e.to_string()))?;
            if current != Some(sid) {
                if let Some(prev) = current {
                    proposals.push(json!({ "supplier_id": prev, "lines": lines }));
                    lines = Vec::new();
                }
                current = Some(sid);
            }
            lines.push(json!({ "sku": sku, "qty": qty }));
        }
        if let Some(prev) = current {
            proposals.push(json!({ "supplier_id": prev, "lines": lines }));
        }
        sqlx::query(
            r#"
            UPDATE m_inbound_shortage
            SET return_status = 'proposed', updated_at = now(), updated_by = $3
            WHERE tenant_id = $1 AND delivery_id = $2 AND active = true AND return_status = 'none'
            "#,
        )
        .bind(call.principal.tenant_id)
        .bind(delivery_id)
        .bind(call.principal.user_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
        Ok(HandlerResult {
            output: json!({ "proposals": proposals }),
            effects: Vec::new(),
        })
    }
}
