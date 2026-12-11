//! Serde structs for module TOML (`deny_unknown_fields`).

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value as JsonValue;

/// `module.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleManifest {
    /// Directory name.
    pub name: String,
    /// Semver of the module package.
    pub version: String,
    /// UI title.
    pub title: String,
    /// Longer description.
    #[serde(default)]
    pub description: String,
    /// Other module names.
    #[serde(default)]
    pub depends_on: Vec<String>,
}

/// `model/<object>.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectModel {
    /// Object id (file stem).
    pub object: String,
    /// Label.
    pub label: String,
    /// Assistant hint.
    #[serde(default)]
    pub description: String,
    /// Display field.
    pub title_field: String,
    /// Sort spec, e.g. `-created_at`.
    pub default_sort: String,
    /// Hidden from AI tools.
    #[serde(default = "default_true")]
    pub ai_visible: bool,
    /// Cloud LLM credentials must not receive this object's tool payload.
    #[serde(default)]
    pub restricted_egress: bool,
    /// Fields for semantic embed.
    #[serde(default)]
    pub embed_fields: Vec<String>,
    /// Share-link eligible.
    #[serde(default)]
    pub portal: bool,
    /// Extra grouping indexes.
    #[serde(default)]
    pub index_for_grouping: Vec<String>,
    /// Business fields.
    #[serde(default)]
    pub field: Vec<FieldDef>,
}

fn default_true() -> bool {
    true
}

/// One `[[field]]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldDef {
    /// Column name.
    pub name: String,
    /// TOML type.
    #[serde(rename = "type")]
    pub ty: FieldType,
    /// Label.
    #[serde(default)]
    pub label: String,
    /// Assistant hint.
    #[serde(default)]
    pub description: String,
    /// NOT NULL.
    #[serde(default)]
    pub required: bool,
    /// Unique per tenant.
    #[serde(default)]
    pub unique: bool,
    /// Create default.
    #[serde(default)]
    pub default: Option<JsonValue>,
    /// `string` only.
    #[serde(default)]
    pub max_length: Option<u32>,
    /// `enum` only.
    #[serde(default)]
    pub values: Option<Vec<String>>,
    /// `ref` only: `module.object`.
    #[serde(rename = "ref")]
    #[serde(default)]
    pub ref_target: Option<String>,
    /// `string`/`text` only.
    #[serde(default)]
    pub searchable: bool,
    /// Redact in audit.
    #[serde(default)]
    pub sensitive: bool,
    /// API cannot write.
    #[serde(default)]
    pub readonly: bool,
    /// Sequence pattern.
    #[serde(default)]
    pub sequence: Option<String>,
    /// Portal field.
    #[serde(default)]
    pub portal_visible: bool,
}

/// Model field type (chapter 17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    /// `text`.
    String,
    /// Long `text`.
    Text,
    /// `bigint`.
    Int,
    /// `numeric(18,4)`.
    Decimal,
    /// `boolean`.
    Bool,
    /// `date`.
    Date,
    /// `timestamptz`.
    Datetime,
    /// `uuid`.
    Uuid,
    /// `text` + CHECK.
    Enum,
    /// `jsonb`.
    Json,
    /// `uuid` FK.
    Ref,
}

/// `security/access.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessFile {
    /// Roles defined here.
    #[serde(default)]
    pub role: Vec<RoleDef>,
    /// Grants.
    #[serde(default)]
    pub grant: Vec<GrantDef>,
    /// Record rules.
    #[serde(default)]
    pub rule: Vec<RuleDef>,
}

/// `[[role]]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleDef {
    /// `module.role`.
    pub code: String,
    /// Title.
    pub title: String,
}

/// `[[grant]]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrantDef {
    /// Role code.
    pub role: String,
    /// `module.object`.
    pub object: String,
    /// Ops.
    pub ops: Vec<String>,
}

/// `[[rule]]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleDef {
    /// Role code.
    pub role: String,
    /// Object.
    pub object: String,
    /// Ops the filter applies to.
    pub ops: Vec<String>,
    /// AND clauses.
    #[serde(default)]
    pub filter: Vec<FilterClause>,
}

/// One filter item.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilterClause {
    /// Field name.
    pub field: String,
    /// Operator.
    pub op: String,
    /// Literal or `$user_id` etc.
    #[serde(default)]
    pub value: Option<JsonValue>,
}

/// `actions.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionsFile {
    /// Actions.
    #[serde(default)]
    pub action: Vec<ActionDef>,
    /// `[[schedule]]` tables; ids/actions/cron checked in `validate_actions`.
    #[serde(default)]
    pub schedule: Vec<toml::Value>,
}

/// `[[action]]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionDef {
    /// `module.snake`.
    pub id: String,
    /// Label.
    pub title: String,
    /// Assistant text.
    pub description: String,
    /// `rust` only.
    #[serde(default = "default_runtime")]
    pub runtime: String,
    /// `builtin:` or `module:`.
    pub handler: String,
    /// Target object for CRUD builtins.
    #[serde(default)]
    pub object: Option<String>,
    /// Permissions.
    pub requires: Vec<String>,
    /// Confirmation.
    #[serde(default)]
    pub confirm: bool,
    /// Timeout override.
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    /// JSON Schema (TOML).
    pub input_schema: JsonValue,
    /// Optional output schema.
    #[serde(default)]
    pub output_schema: Option<JsonValue>,
    /// Handler params.
    #[serde(default)]
    pub params: HashMap<String, JsonValue>,
    /// BYOK injection.
    #[serde(default)]
    pub needs_llm: bool,
}

fn default_runtime() -> String {
    "rust".into()
}

/// `connectors/<type>.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectorMapping {
    /// Connector type id.
    pub connector_type: String,
    /// Sync blocks in file order.
    #[serde(default)]
    pub sync: Vec<SyncBlock>,
}

/// `[[sync]]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncBlock {
    /// Canonical object.
    pub object: String,
    /// Remote resource.
    pub remote: String,
    /// Remote id field.
    pub id_field: String,
    /// Soft-delete missing.
    #[serde(default)]
    pub deactivate_missing: bool,
    /// Canonical → remote field.
    #[serde(default)]
    pub fields: HashMap<String, String>,
    /// FK resolution.
    #[serde(default)]
    pub refs: HashMap<String, SyncRef>,
    /// Insert defaults.
    #[serde(default)]
    pub defaults: HashMap<String, JsonValue>,
}

/// `refs.<field>`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyncRef {
    /// Canonical object.
    pub object: String,
    /// Remote field holding the foreign id.
    pub remote_field: String,
}

/// Postgres type expected for a field (information_schema).
pub fn postgres_udt(ty: FieldType) -> &'static str {
    match ty {
        FieldType::String | FieldType::Text | FieldType::Enum => "text",
        FieldType::Int => "int8",
        FieldType::Decimal => "numeric",
        FieldType::Bool => "bool",
        FieldType::Date => "date",
        FieldType::Datetime => "timestamptz",
        FieldType::Uuid | FieldType::Ref => "uuid",
        FieldType::Json => "jsonb",
    }
}
