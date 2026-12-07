//! Parse and validate module TOML (`deny_unknown_fields`).

#![forbid(unsafe_code)]

mod error;
mod migrate_gen;
mod parse;
mod registry;
mod types;
mod validate;

pub use error::ModuleError;
pub use migrate_gen::{CatalogColumn, MigrationPlan, create_table_sql, plan as migration_plan};
pub use registry::ModuleRegistry;
pub use types::{
    AccessFile, ActionDef, ConnectorMapping, FieldDef, FieldType, ModuleManifest, ObjectModel,
    SyncBlock, SyncRef, postgres_udt,
};
pub use validate::{LoadedModule, ident_ok, system_columns, table_name};
