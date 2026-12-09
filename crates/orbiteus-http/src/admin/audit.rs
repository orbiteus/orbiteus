//! `GET /api/v2/admin/audit`.

use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

use super::AdminUser;
use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize, Default)]
pub struct AuditQuery {
    object: Option<String>,
    record_id: Option<Uuid>,
    user_id: Option<Uuid>,
    actor: Option<String>,
    operation: Option<String>,
    from: Option<String>,
    to: Option<String>,
    #[serde(default = "default_limit")]
    limit: i64,
    #[serde(default)]
    offset: i64,
}

fn default_limit() -> i64 {
    50
}

/// Tenant-scoped audit list.
#[utoipa::path(get, path = "/api/v2/admin/audit", operation_id = "get_api_v2_admin_audit", tag = "admin", summary = "Audit log", responses((status = 200, description = "ok")))]
pub async fn list_audit(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Query(q): Query<AuditQuery>,
) -> Result<Json<Value>, ApiError> {
    if !(1..=200).contains(&q.limit) || q.offset < 0 {
        return Err(ApiError::Query("limit 1..=200, offset >= 0".into()));
    }
    let from = parse_ts(q.from.as_deref())?;
    let to = parse_ts(q.to.as_deref())?;
    let rows = sqlx::query(
        r#"
        SELECT id, actor, user_id, request_id, object, record_id, operation, action_id,
               outcome, diff, metadata, created_at
        FROM kernel_audit_log
        WHERE tenant_id = $1
          AND ($2::text IS NULL OR object = $2)
          AND ($3::uuid IS NULL OR record_id = $3)
          AND ($4::uuid IS NULL OR user_id = $4)
          AND ($5::text IS NULL OR actor = $5)
          AND ($6::text IS NULL OR operation = $6)
          AND ($7::timestamptz IS NULL OR created_at >= $7)
          AND ($8::timestamptz IS NULL OR created_at <= $8)
        ORDER BY created_at DESC
        LIMIT $9 OFFSET $10
        "#,
    )
    .bind(admin.principal.tenant_id)
    .bind(q.object.as_deref())
    .bind(q.record_id)
    .bind(q.user_id)
    .bind(q.actor.as_deref())
    .bind(q.operation.as_deref())
    .bind(from)
    .bind(to)
    .bind(q.limit)
    .bind(q.offset)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut items = Vec::new();
    for row in rows {
        let created: OffsetDateTime = row
            .try_get("created_at")
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        items.push(json!({
            "id": row.try_get::<Uuid, _>("id").map_err(|e| ApiError::Internal(e.to_string()))?,
            "actor": row.try_get::<String, _>("actor").map_err(|e| ApiError::Internal(e.to_string()))?,
            "user_id": row.try_get::<Option<Uuid>, _>("user_id").map_err(|e| ApiError::Internal(e.to_string()))?,
            "request_id": row.try_get::<String, _>("request_id").map_err(|e| ApiError::Internal(e.to_string()))?,
            "object": row.try_get::<Option<String>, _>("object").map_err(|e| ApiError::Internal(e.to_string()))?,
            "record_id": row.try_get::<Option<Uuid>, _>("record_id").map_err(|e| ApiError::Internal(e.to_string()))?,
            "operation": row.try_get::<String, _>("operation").map_err(|e| ApiError::Internal(e.to_string()))?,
            "action_id": row.try_get::<Option<String>, _>("action_id").map_err(|e| ApiError::Internal(e.to_string()))?,
            "outcome": row.try_get::<String, _>("outcome").map_err(|e| ApiError::Internal(e.to_string()))?,
            "diff": row.try_get::<Option<Value>, _>("diff").map_err(|e| ApiError::Internal(e.to_string()))?,
            "metadata": row.try_get::<Value, _>("metadata").map_err(|e| ApiError::Internal(e.to_string()))?,
            "created_at": created.format(&Rfc3339).unwrap_or_default(),
        }));
    }
    Ok(Json(
        json!({ "items": items, "limit": q.limit, "offset": q.offset }),
    ))
}

fn parse_ts(raw: Option<&str>) -> Result<Option<OffsetDateTime>, ApiError> {
    match raw {
        None => Ok(None),
        Some(s) => OffsetDateTime::parse(s, &Rfc3339)
            .map(Some)
            .map_err(|_| ApiError::Query("from/to must be RFC3339".into())),
    }
}
