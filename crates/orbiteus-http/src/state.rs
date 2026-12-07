//! Process-wide HTTP state (T03 subset of the full AppState).

use std::sync::Arc;
use std::time::Duration;

use orbiteus_core::Config;
use orbiteus_rbac::{PolicySet, RoleCache};
use redis::aio::ConnectionManager;
use sea_orm::DatabaseConnection;
use sqlx::PgPool;
use tokio::time::timeout;

use crate::error::ApiError;

/// Shared by Axum handlers.
#[derive(Clone)]
pub struct AppState {
    /// Loaded `ORB_*` config.
    pub cfg: Arc<Config>,
    /// SeaORM pool.
    pub db: DatabaseConnection,
    /// sqlx pool (health, bootstrap, counters).
    pub sqlx: PgPool,
    /// Redis connection manager.
    pub redis: ConnectionManager,
    /// Compiled grants.
    pub policies: Arc<PolicySet>,
    /// User role cache.
    pub role_cache: Arc<RoleCache>,
}

impl AppState {
    /// Build state with kernel-only RBAC (tests / T03).
    pub fn with_pools(
        cfg: Arc<Config>,
        db: DatabaseConnection,
        sqlx: PgPool,
        redis: ConnectionManager,
    ) -> Self {
        let policies = Arc::new(PolicySet::kernel_only());
        let role_cache = Arc::new(RoleCache::new(
            sqlx.clone(),
            redis.clone(),
            policies.clone(),
        ));
        Self {
            cfg,
            db,
            sqlx,
            redis,
            policies,
            role_cache,
        }
    }
}

impl AppState {
    /// `SELECT 1` and Redis `PING` with a 1 s budget each.
    pub async fn ready_probe(&self) -> Result<(), ApiError> {
        let db_ok = timeout(
            Duration::from_secs(1),
            sqlx::query("SELECT 1").execute(&self.sqlx),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .is_some();
        let redis_ok = ping_redis(&self.redis).await;
        if db_ok && redis_ok {
            Ok(())
        } else {
            Err(ApiError::NotReady {
                db: if db_ok { "ok" } else { "down" },
                redis: if redis_ok { "ok" } else { "down" },
            })
        }
    }
}

async fn ping_redis(redis: &ConnectionManager) -> bool {
    let mut conn = redis.clone();
    timeout(
        Duration::from_secs(1),
        redis::cmd("PING").query_async::<String>(&mut conn),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .is_some()
}

/// Open Redis from `ORB_REDIS_URL`.
pub async fn connect_redis(url: &str) -> Result<ConnectionManager, redis::RedisError> {
    let client = redis::Client::open(url)?;
    ConnectionManager::new(client).await
}
