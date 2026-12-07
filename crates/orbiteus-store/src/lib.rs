//! SeaORM/sqlx store: pool, migrations, audit, outbox, idempotency.

#![forbid(unsafe_code)]

pub mod audit;
pub mod db;
pub mod error;
pub mod idempotency;
pub mod migrate;
pub mod objects;
pub mod outbox;

pub use audit::{AuditEntry, Outcome, record, record_standalone};
pub use db::{connect_sea, connect_sqlx};
pub use error::{PgTransaction, StoreError};
pub use migrate::{MigrateReport, MigrationDirs, pending, run as migrate};
pub use outbox::enqueue;
