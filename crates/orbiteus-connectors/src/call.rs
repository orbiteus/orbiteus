//! Resolve instance + execute `call` (sync action / outbox).

use orbiteus_core::Config;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::ctx::ConnectorCtx;
use crate::error::ConnectorError;
use crate::registry::ConnectorRegistry;

/// Pick enabled instance: unique type, or `connector_instance` name.
pub async fn resolve_instance(
    pool: &PgPool,
    tenant_id: Uuid,
    connector_type: &str,
    instance_name: Option<&str>,
) -> Result<orbiteus_store::connectors::ConnectorInstance, ConnectorError> {
    let rows = orbiteus_store::connectors::enabled_of_type(pool, tenant_id, connector_type)
        .await
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    if rows.is_empty() {
        return Err(ConnectorError::InvalidInput(format!(
            "no enabled `{connector_type}` instance"
        )));
    }
    if let Some(name) = instance_name {
        return rows
            .into_iter()
            .find(|r| r.name == name)
            .ok_or_else(|| ConnectorError::InvalidInput(format!("instance `{name}` not found")));
    }
    if rows.len() > 1 {
        return Err(ConnectorError::InvalidInput(
            "multiple instances; pass connector_instance".into(),
        ));
    }
    rows.into_iter()
        .next()
        .ok_or_else(|| ConnectorError::Internal("empty after check".into()))
}

/// Decrypt secrets (never log).
pub fn decrypt_secrets(cfg: &Config, blob: Option<&[u8]>) -> Result<Value, ConnectorError> {
    let Some(blob) = blob.filter(|b| !b.is_empty()) else {
        return Ok(Value::Object(serde_json::Map::new()));
    };
    let plain = orbiteus_auth::crypto::decrypt(cfg, blob)
        .map_err(|e| ConnectorError::Internal(e.to_string()))?;
    serde_json::from_slice(&plain).map_err(|e| ConnectorError::Internal(e.to_string()))
}

/// Run a named operation on a resolved instance.
#[allow(clippy::too_many_arguments)]
pub async fn execute_call(
    pool: &PgPool,
    cfg: &Config,
    registry: &ConnectorRegistry,
    http: &reqwest::Client,
    tenant_id: Uuid,
    connector_type: &str,
    instance_name: Option<&str>,
    operation: &str,
    input: Value,
    request_id: &str,
) -> Result<Value, ConnectorError> {
    let inst = resolve_instance(pool, tenant_id, connector_type, instance_name).await?;
    let fun = registry.get(&inst.connector_type).ok_or_else(|| {
        ConnectorError::InvalidInput(format!("unknown type `{}`", inst.connector_type))
    })?;
    let secrets = decrypt_secrets(cfg, inst.secret_enc.as_deref())?;
    let ctx = ConnectorCtx {
        tenant_id,
        instance_id: inst.id,
        instance_name: inst.name,
        config: inst.config,
        secrets,
        http: http.clone(),
        request_id: request_id.to_string(),
    };
    fun.call(&ctx, operation, input).await
}

/// Health for an instance row.
pub async fn execute_health(
    cfg: &Config,
    registry: &ConnectorRegistry,
    http: &reqwest::Client,
    inst: &orbiteus_store::connectors::ConnectorInstance,
    request_id: &str,
) -> Result<(), ConnectorError> {
    let fun = registry.get(&inst.connector_type).ok_or_else(|| {
        ConnectorError::InvalidInput(format!("unknown type `{}`", inst.connector_type))
    })?;
    let secrets = decrypt_secrets(cfg, inst.secret_enc.as_deref())?;
    let ctx = ConnectorCtx {
        tenant_id: inst.tenant_id,
        instance_id: inst.id,
        instance_name: inst.name.clone(),
        config: inst.config.clone(),
        secrets,
        http: http.clone(),
        request_id: request_id.to_string(),
    };
    fun.health(&ctx).await
}
