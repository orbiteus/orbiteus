//! Short-lived PAT + user-flag cache so rate-limit and extract share one lookup.

use std::sync::Arc;
use std::time::{Duration, Instant};

use dashmap::DashMap;
use time::OffsetDateTime;
use uuid::Uuid;

const TTL: Duration = Duration::from_secs(30);
const TOUCH_EVERY: Duration = Duration::from_secs(60);

/// Cached PAT identity.
#[derive(Clone)]
pub struct CachedPat {
    /// Token row id.
    pub token_id: Uuid,
    /// Owner.
    pub user_id: Uuid,
    /// Tenant.
    pub tenant_id: Uuid,
    /// Superadmin flag at load time.
    pub is_superadmin: bool,
    /// Expiry.
    pub expires_at: Option<OffsetDateTime>,
    loaded: Instant,
    last_touch: Instant,
}

/// Process-local map keyed by token hash.
#[derive(Clone, Default)]
pub struct PatCache {
    by_hash: Arc<DashMap<String, CachedPat>>,
    by_user: Arc<DashMap<Uuid, Vec<String>>>,
}

impl PatCache {
    /// Insert a successful lookup.
    pub fn insert(&self, hash: String, row: CachedPat) {
        self.by_user
            .entry(row.user_id)
            .or_default()
            .push(hash.clone());
        self.by_hash.insert(hash, row);
    }

    /// Hit if still fresh and not expired.
    pub fn get(&self, hash: &str) -> Option<CachedPat> {
        let row = self.by_hash.get(hash)?;
        if row.loaded.elapsed() > TTL {
            drop(row);
            self.by_hash.remove(hash);
            return None;
        }
        if row
            .expires_at
            .is_some_and(|e| e < OffsetDateTime::now_utc())
        {
            return None;
        }
        Some(row.clone())
    }

    /// Whether `last_used_at` should be written.
    pub fn should_touch(&self, hash: &str) -> bool {
        let Some(mut row) = self.by_hash.get_mut(hash) else {
            return true;
        };
        if row.last_touch.elapsed() >= TOUCH_EVERY {
            row.last_touch = Instant::now();
            true
        } else {
            false
        }
    }

    /// Drop every cached PAT for this user (revoke / disable).
    pub fn invalidate_user(&self, user_id: Uuid) {
        if let Some((_, hashes)) = self.by_user.remove(&user_id) {
            for h in hashes {
                self.by_hash.remove(&h);
            }
        }
    }
}

impl CachedPat {
    /// Build from a SQL row.
    pub fn new(
        token_id: Uuid,
        user_id: Uuid,
        tenant_id: Uuid,
        is_superadmin: bool,
        expires_at: Option<OffsetDateTime>,
    ) -> Self {
        let now = Instant::now();
        Self {
            token_id,
            user_id,
            tenant_id,
            is_superadmin,
            expires_at,
            loaded: now,
            last_touch: now.checked_sub(TOUCH_EVERY).unwrap_or(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbiteus_core::new_id;

    #[test]
    fn miss_then_hit_then_user_invalidate() {
        let c = PatCache::default();
        let hash = "abc".to_string();
        let uid = new_id();
        assert!(c.get(&hash).is_none());
        c.insert(
            hash.clone(),
            CachedPat::new(new_id(), uid, new_id(), false, None),
        );
        assert!(c.get(&hash).is_some());
        c.invalidate_user(uid);
        assert!(c.get(&hash).is_none());
    }
}
