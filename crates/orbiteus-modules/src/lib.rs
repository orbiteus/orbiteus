//! Parse and validate module TOML (`deny_unknown_fields`).

#![forbid(unsafe_code)]

mod error;
mod parse;
mod registry;
mod types;
mod validate;

pub use error::ModuleError;
pub use registry::ModuleRegistry;
pub use types::{
    AccessFile, ActionDef, ConnectorMapping, FieldDef, FieldType, ModuleManifest, ObjectModel,
    postgres_udt,
};
pub use validate::{LoadedModule, system_columns, table_name};
