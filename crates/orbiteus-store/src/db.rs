//! Database pools (SeaORM + sqlx) from `ORB_DATABASE_URL`.

use sea_orm::{ConnectOptions, Database, DatabaseConnection};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::error::StoreError;

/// Open a SeaORM Postgres pool (object CRUD).
pub async fn connect_sea(
    database_url: &str,
    max_connections: u32,
) -> Result<DatabaseConnection, StoreError> {
    let mut opt = ConnectOptions::new(database_url.to_owned());
    opt.max_connections(max_connections);
    Ok(Database::connect(opt).await?)
}

/// Open a sqlx Postgres pool (migrations, audit, outbox, bulk).
pub async fn connect_sqlx(database_url: &str, max_connections: u32) -> Result<PgPool, StoreError> {
    Ok(PgPoolOptions::new()
        .max_connections(max_connections)
        .connect(database_url)
        .await?)
}
