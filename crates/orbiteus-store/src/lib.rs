//! SeaORM/sqlx store: pool, migrations, audit, outbox, idempotency.

#![forbid(unsafe_code)]

pub mod action_runs;
pub mod audit;
pub mod connectors;
pub mod db;
pub mod error;
pub mod idempotency;
pub mod migrate;
pub mod objects;
pub mod outbox;
pub mod sequences;

pub use audit::{AuditEntry, Outcome, prune_all, prune_tenant, record, record_standalone};
pub use db::{connect_sea, connect_sqlx};
pub use error::{PgTransaction, StoreError};
pub use migrate::{MigrateReport, MigrationDirs, pending, run as migrate};
pub use outbox::{OutboxRow, claim, defer_unhandled, enqueue, finish_claimed, reset_stale_running};
