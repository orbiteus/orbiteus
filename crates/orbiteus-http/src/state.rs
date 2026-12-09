//! Process-wide HTTP state (T03 subset of the full AppState).

use std::sync::Arc;
use std::time::Duration;

use orbiteus_actions::HandlerRegistry;
use orbiteus_connectors::ConnectorRegistry;
use orbiteus_core::Config;
use orbiteus_modules::ModuleRegistry;
use orbiteus_rbac::{PolicySet, RoleCache};
use redis::aio::ConnectionManager;
use sea_orm::DatabaseConnection;
use sqlx::PgPool;
use tokio::time::timeout;
use uuid::Uuid;

use crate::auth::pat_cache::PatCache;
use crate::error::ApiError;
use crate::realtime::RealtimeHub;
use dashmap::DashMap;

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
    /// Loaded modules (empty in kernel-only tests).
    pub registry: Arc<ModuleRegistry>,
    /// Compiled `module:` handlers.
    pub handlers: Arc<HandlerRegistry>,
    /// Connector types.
    pub connectors: Arc<ConnectorRegistry>,
    /// Outbound HTTP (rustls aws-lc-rs).
    pub http: reqwest::Client,
    /// Redis pub/sub fan-out for SSE.
    pub realtime: Arc<RealtimeHub>,
    /// SSE keep-alive interval (20 s in production).
    pub sse_keepalive: Duration,
    /// PAT + user-flag cache (rate layer + extractor).
    pub pat_cache: Arc<PatCache>,
    /// In-process rate-limit windows (`bucket:id:window` → count).
    pub rate_local: Arc<DashMap<String, i64>>,
}

impl AppState {
    /// Build state with kernel-only RBAC (tests / T03).
    pub fn with_pools(
        cfg: Arc<Config>,
        db: DatabaseConnection,
        sqlx: PgPool,
        redis: ConnectionManager,
    ) -> Self {
        Self::with_registry(cfg, db, sqlx, redis, Arc::new(ModuleRegistry::default()))
    }

    /// State with a loaded module registry and compiled grants.
    pub fn with_registry(
        cfg: Arc<Config>,
        db: DatabaseConnection,
        sqlx: PgPool,
        redis: ConnectionManager,
        registry: Arc<ModuleRegistry>,
    ) -> Self {
        Self::with_registry_and_handlers(
            cfg,
            db,
            sqlx,
            redis,
            registry,
            Arc::new(HandlerRegistry::product()),
        )
    }

    /// Override compiled `module:` handlers (tests).
    pub fn with_registry_and_handlers(
        cfg: Arc<Config>,
        db: DatabaseConnection,
        sqlx: PgPool,
        redis: ConnectionManager,
        registry: Arc<ModuleRegistry>,
        handlers: Arc<HandlerRegistry>,
    ) -> Self {
        let policies = Arc::new(
            PolicySet::from_registry(registry.as_ref())
                .unwrap_or_else(|_| PolicySet::kernel_only()),
        );
        let role_cache = Arc::new(RoleCache::new(
            sqlx.clone(),
            redis.clone(),
            policies.clone(),
        ));
        let http = orbiteus_connectors::http_client()
            .unwrap_or_else(|e| panic!("outbound HTTP client (aws-lc-rs rustls) failed: {e}"));
        let realtime = RealtimeHub::new();
        realtime.spawn_subscriber(cfg.redis_url.clone());
        Self {
            cfg,
            db,
            sqlx,
            redis,
            policies,
            role_cache,
            registry,
            handlers,
            connectors: Arc::new(ConnectorRegistry::product()),
            http,
            realtime,
            sse_keepalive: Duration::from_secs(20),
            pat_cache: Arc::new(PatCache::default()),
            rate_local: Arc::new(DashMap::new()),
        }
    }
}

impl AppState {
    /// Post-commit object event for workplace SSE (RBAC applied at subscribe).
    pub async fn notify_object(
        &self,
        tenant_id: Uuid,
        object: &str,
        record_id: Option<Uuid>,
        op: &str,
    ) {
        let mut redis = self.redis.clone();
        crate::realtime::fanout_object(
            &self.realtime,
            &mut redis,
            tenant_id,
            object,
            record_id,
            op,
        )
        .await;
    }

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
