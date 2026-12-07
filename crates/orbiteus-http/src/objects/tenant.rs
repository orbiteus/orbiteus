//! Per-tenant module enablement (F13).

use uuid::Uuid;

use crate::error::ApiError;
use crate::state::AppState;

const CORE: &[&str] = &["base", "knowledge"];

/// Core modules cannot be disabled.
pub fn is_core(module: &str) -> bool {
    CORE.contains(&module)
}

/// `false` ⇒ treat as 404 for this tenant.
pub async fn enabled(state: &AppState, tenant_id: Uuid, module: &str) -> Result<bool, ApiError> {
    if is_core(module) {
        return Ok(true);
    }
    let row: Option<(bool,)> = sqlx::query_as(
        "SELECT enabled FROM kernel_tenant_modules WHERE tenant_id = $1 AND module = $2",
    )
    .bind(tenant_id)
    .bind(module)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(row.map(|r| r.0).unwrap_or(true))
}

/// 404 when the tenant disabled the module.
pub async fn require(state: &AppState, tenant_id: Uuid, module: &str) -> Result<(), ApiError> {
    if enabled(state, tenant_id, module).await? {
        Ok(())
    } else {
        Err(ApiError::NotFound)
    }
}
