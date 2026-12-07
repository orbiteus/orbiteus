//! In-process role cache + Redis invalidation.

use std::sync::Arc;
use std::time::{Duration, Instant};

use dashmap::DashMap;
use redis::aio::ConnectionManager;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::RbacError;
use crate::policy::PolicySet;

const TTL: Duration = Duration::from_secs(60);
/// Pub/sub channel.
pub const INVALIDATE_CHANNEL: &str = "orb:rbac:invalidate";

/// `(tenant, user)` → roles.
pub struct RoleCache {
    map: DashMap<(Uuid, Uuid), (Vec<String>, Instant)>,
    pool: PgPool,
    redis: ConnectionManager,
    policies: Arc<PolicySet>,
}

impl RoleCache {
    /// New cache. Unknown role codes vs `PolicySet.roles` are dropped.
    pub fn new(pool: PgPool, redis: ConnectionManager, policies: Arc<PolicySet>) -> Self {
        Self {
            map: DashMap::new(),
            pool,
            redis,
            policies,
        }
    }

    /// Roles for the user (DB if miss / TTL).
    pub async fn get(&self, tenant_id: Uuid, user_id: Uuid) -> Result<Vec<String>, RbacError> {
        let key = (tenant_id, user_id);
        if let Some(ent) = self.map.get(&key)
            && ent.1.elapsed() < TTL
        {
            return Ok(ent.0.clone());
        }
        let roles = self.load(tenant_id, user_id).await?;
        self.map.insert(key, (roles.clone(), Instant::now()));
        Ok(roles)
    }

    /// Drop local entry.
    pub fn evict(&self, tenant_id: Uuid, user_id: Uuid) {
        self.map.remove(&(tenant_id, user_id));
    }

    /// Evict local + `PUBLISH` so other replicas drop too.
    pub async fn invalidate(&self, tenant_id: Uuid, user_id: Uuid) -> Result<(), RbacError> {
        self.evict(tenant_id, user_id);
        let mut conn = self.redis.clone();
        let payload = format!("{tenant_id}:{user_id}");
        redis::cmd("PUBLISH")
            .arg(INVALIDATE_CHANNEL)
            .arg(&payload)
            .query_async::<isize>(&mut conn)
            .await?;
        Ok(())
    }

    /// Subscribe to `orb:rbac:invalidate` until the process exits.
    pub fn spawn_subscriber(self: &Arc<Self>, redis_url: String) {
        let cache = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                match subscribe_once(&cache, &redis_url).await {
                    Ok(()) => tracing::warn!("rbac invalidate subscriber ended; reconnecting"),
                    Err(e) => tracing::warn!(error = %e, "rbac invalidate subscriber failed"),
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        });
    }

    /// Apply a pub/sub payload `tenant:user`.
    pub fn apply_invalidate_payload(&self, payload: &str) {
        let Some((t, u)) = payload.split_once(':') else {
            return;
        };
        let Ok(tenant) = Uuid::parse_str(t) else {
            return;
        };
        let Ok(user) = Uuid::parse_str(u) else {
            return;
        };
        self.evict(tenant, user);
    }

    async fn load(&self, tenant_id: Uuid, user_id: Uuid) -> Result<Vec<String>, RbacError> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT role_code FROM kernel_user_roles WHERE tenant_id = $1 AND user_id = $2",
        )
        .bind(tenant_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::new();
        for (code,) in rows {
            if self.policies.roles.contains(&code) {
                out.push(code);
            } else {
                tracing::warn!(role = %code, "ignoring role not in PolicySet");
            }
        }
        Ok(out)
    }
}

async fn subscribe_once(cache: &RoleCache, redis_url: &str) -> Result<(), RbacError> {
    let client = redis::Client::open(redis_url)?;
    let mut pubsub = client.get_async_pubsub().await?;
    pubsub.subscribe(INVALIDATE_CHANNEL).await?;
    let mut stream = pubsub.on_message();
    while let Some(msg) = futures::StreamExt::next(&mut stream).await {
        let payload: String = msg.get_payload().unwrap_or_default();
        cache.apply_invalidate_payload(&payload);
    }
    Ok(())
}
