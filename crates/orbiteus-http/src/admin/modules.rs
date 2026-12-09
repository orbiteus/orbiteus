//! Per-tenant module enablement.

use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};

use super::AdminUser;
use crate::error::ApiError;
use crate::objects::tenant;
use crate::state::AppState;

/// Installed modules + enabled flag.
#[utoipa::path(get, path = "/api/v2/admin/modules", operation_id = "get_api_v2_admin_modules", tag = "admin", summary = "List modules", responses((status = 200, description = "ok")))]
pub async fn list(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let mut items = Vec::new();
    for name in &state.registry.order {
        if name == "inbound" {
            continue;
        }
        let m = &state.registry.modules[name];
        let on = tenant::enabled(&state, user.principal.tenant_id, name).await?;
        items.push(json!({
            "name": name,
            "version": m.version,
            "title": m.name,
            "enabled": on,
            "core": tenant::is_core(name),
            "depends_on": m.depends_on,
        }));
    }
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
pub struct PutBody {
    enabled: bool,
}

/// Enable/disable (core cannot disable).
#[utoipa::path(put, path = "/api/v2/admin/modules/{name}", operation_id = "put_api_v2_admin_modules_name", tag = "admin", summary = "Put module", responses((status = 200, description = "ok")))]
pub async fn put(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(name): Path<String>,
    Json(body): Json<PutBody>,
) -> Result<Json<Value>, ApiError> {
    if tenant::is_core(&name) && !body.enabled {
        return Err(ApiError::Forbidden);
    }
    if !state.registry.modules.contains_key(&name) {
        return Err(ApiError::NotFound);
    }
    if !body.enabled {
        for other in state.registry.modules.values() {
            if other.depends_on.iter().any(|d| d == &name)
                && tenant::enabled(&state, user.principal.tenant_id, &other.name).await?
            {
                return Err(ApiError::Domain {
                    code: "module.depends".into(),
                    detail: format!("{} depends on {name}", other.name),
                });
            }
        }
    }
    sqlx::query(
        r#"
        INSERT INTO kernel_tenant_modules (tenant_id, module, enabled, changed_at)
        VALUES ($1,$2,$3, now())
        ON CONFLICT (tenant_id, module) DO UPDATE SET enabled = EXCLUDED.enabled, changed_at = now()
        "#,
    )
    .bind(user.principal.tenant_id)
    .bind(&name)
    .bind(body.enabled)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut redis = state.redis.clone();
    let _: Result<(), _> = redis::cmd("PUBLISH")
        .arg("orb:modules:invalidate")
        .arg(user.principal.tenant_id.to_string())
        .query_async(&mut redis)
        .await;
    state
        .notify_object(
            user.principal.tenant_id,
            "kernel.module",
            Some(user.principal.tenant_id),
            "update",
        )
        .await;
    Ok(Json(json!({ "name": name, "enabled": body.enabled })))
}
