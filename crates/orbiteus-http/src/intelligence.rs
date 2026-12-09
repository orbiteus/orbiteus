//! Intelligence export (T47).

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::admin::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize, Default)]
pub struct ExportBody {
    #[serde(default)]
    tenant_id: Option<Uuid>,
}

fn redact_line(s: &str) -> String {
    let mut out = s.to_string();
    for needle in ["orb_pat_", "sk-", "api_key", "password", "smtp"] {
        if out.contains(needle) {
            out = out.replace(needle, "***");
        }
    }
    out
}

/// JSONL of redacted run traces. Cross-tenant 404 via tenant_id bind.
#[utoipa::path(post, path = "/api/v2/admin/intelligence/export", operation_id = "post_api_v2_admin_intelligence_export", tag = "admin", summary = "Export intelligence JSONL", responses((status = 200, description = "ok")))]
pub async fn export(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<ExportBody>,
) -> Result<(StatusCode, String), ApiError> {
    let asked = body.tenant_id;
    if let Some(tid) = asked
        && tid != user.principal.tenant_id
    {
        return Err(ApiError::NotFound);
    }
    let rows = sqlx::query(
        "SELECT id, prompt, output, messages FROM kernel_agent_runs WHERE tenant_id = $1 ORDER BY created_at DESC LIMIT 500",
    )
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut lines = Vec::new();
    lines.push(
        json!({
            "manifest": true,
            "tenant_id": user.principal.tenant_id,
            "count": rows.len()
        })
        .to_string(),
    );
    for r in rows {
        let prompt: String = r.try_get("prompt").unwrap_or_default();
        let output: Option<String> = r.try_get("output").ok().flatten();
        let messages: Value = r.try_get("messages").unwrap_or(json!([]));
        let rec = json!({
            "id": r.get::<Uuid, _>("id"),
            "prompt": redact_line(&prompt),
            "output": output.as_deref().map(redact_line),
            "messages": messages,
        });
        lines.push(redact_line(&rec.to_string()));
    }
    sqlx::query(
        r#"
        INSERT INTO kernel_audit_log (id, tenant_id, actor, user_id, request_id, object, operation)
        VALUES ($1,$2,'user',$3,$4,'kernel.eval','intelligence.export')
        "#,
    )
    .bind(orbiteus_core::new_id())
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .bind(&user.principal.request_id)
    .execute(&state.sqlx)
    .await
    .ok();
    Ok((StatusCode::OK, lines.join("\n")))
}
