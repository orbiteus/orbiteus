//! Product `modules/base` `module:` handlers.

use async_trait::async_trait;
use orbiteus_core::new_id;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use crate::error::ActionError;
use crate::handlers::{HandlerResult, ModuleCall, ModuleFn};
use orbiteus_store::PgTransaction;

fn uuid_field(input: &serde_json::Value, key: &str) -> Result<Uuid, ActionError> {
    input
        .get(key)
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| ActionError::Internal(format!("{key} required")))
}

async fn author_name(tx: &mut PgTransaction<'_>, user_id: Uuid) -> String {
    sqlx::query("SELECT name FROM kernel_users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .ok()
        .flatten()
        .and_then(|r| r.try_get::<String, _>("name").ok())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Staff".into())
}

/// Set `follow_up` / `follow_up_note` on `base.company`.
pub struct FlagCompany;

#[async_trait]
impl ModuleFn for FlagCompany {
    async fn invoke(
        &self,
        tx: &mut PgTransaction<'_>,
        call: ModuleCall<'_>,
    ) -> Result<HandlerResult, ActionError> {
        let id = uuid_field(call.input, "id")?;
        let follow_up = call
            .input
            .get("follow_up")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let note = call
            .input
            .get("note")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let n = sqlx::query(
            r#"
            UPDATE m_base_company
            SET follow_up = $1,
                follow_up_note = $2,
                updated_at = now(),
                updated_by = $3
            WHERE id = $4 AND tenant_id = $5 AND active
            "#,
        )
        .bind(follow_up)
        .bind(if note.is_empty() { None } else { Some(note) })
        .bind(call.principal.user_id)
        .bind(id)
        .bind(call.principal.tenant_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?
        .rows_affected();
        if n == 0 {
            return Err(ActionError::ObjectNotFound);
        }
        Ok(HandlerResult {
            output: json!({ "id": id, "follow_up": follow_up, "note": note }),
            effects: Vec::new(),
        })
    }
}

/// Insert a staff comment on `base.company`.
pub struct NoteCompany;

#[async_trait]
impl ModuleFn for NoteCompany {
    async fn invoke(
        &self,
        tx: &mut PgTransaction<'_>,
        call: ModuleCall<'_>,
    ) -> Result<HandlerResult, ActionError> {
        let rec = uuid_field(call.input, "id")?;
        let body = call
            .input
            .get("body")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .trim();
        if body.is_empty() || body.len() > 5000 {
            return Err(ActionError::Domain {
                code: "action.bad_body".into(),
                message: "body must be 1..=5000".into(),
            });
        }
        let exists = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM m_base_company WHERE id = $1 AND tenant_id = $2 AND active",
        )
        .bind(rec)
        .bind(call.principal.tenant_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
        if exists == 0 {
            return Err(ActionError::ObjectNotFound);
        }
        let cid = new_id();
        let name = author_name(tx, call.principal.user_id).await;
        sqlx::query(
            r#"
            INSERT INTO kernel_comments
              (id, tenant_id, object, record_id, author_kind, author_id, author_name, body)
            VALUES ($1,$2,'base.company',$3,'user',$4,$5,$6)
            "#,
        )
        .bind(cid)
        .bind(call.principal.tenant_id)
        .bind(rec)
        .bind(call.principal.user_id)
        .bind(&name)
        .bind(body)
        .execute(&mut **tx)
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
        Ok(HandlerResult {
            output: json!({ "id": cid, "record_id": rec }),
            effects: Vec::new(),
        })
    }
}
