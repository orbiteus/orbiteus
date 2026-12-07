//! Connector trait and call context.

use serde_json::Value;
use uuid::Uuid;

use crate::error::ConnectorError;

/// Decrypted secrets JSON (never logged).
pub type SecretJson = Value;

/// Per-call context (no process globals).
pub struct ConnectorCtx {
    /// Tenant.
    pub tenant_id: Uuid,
    /// Instance row.
    pub instance_id: Uuid,
    /// Instance name.
    pub instance_name: String,
    /// Non-secret config.
    pub config: Value,
    /// Decrypted secrets.
    pub secrets: SecretJson,
    /// Shared client.
    pub http: reqwest::Client,
    /// Request id.
    pub request_id: String,
}

/// One pull page.
pub struct PullPage {
    /// Records.
    pub records: Vec<serde_json::Map<String, Value>>,
    /// Next cursor; `None` = done.
    pub next_cursor: Option<String>,
}

/// One compiled connector type.
#[async_trait::async_trait]
pub trait Connector: Send + Sync + 'static {
    /// Stable type id.
    fn connector_type(&self) -> &'static str;
    /// JSON Schema for config.
    fn config_schema(&self) -> Value;
    /// JSON Schema for secrets.
    fn secrets_schema(&self) -> Value;
    /// Cheap connectivity check.
    async fn health(&self, ctx: &ConnectorCtx) -> Result<(), ConnectorError>;
    /// One page of remote records.
    async fn pull(
        &self,
        ctx: &ConnectorCtx,
        remote: &str,
        cursor: Option<String>,
    ) -> Result<PullPage, ConnectorError>;
    /// Named operation.
    async fn call(
        &self,
        ctx: &ConnectorCtx,
        operation: &str,
        input: Value,
    ) -> Result<Value, ConnectorError>;
}
