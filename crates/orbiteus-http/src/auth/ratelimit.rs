//! Redis fixed-window counters (chapter 23). Production fail-closed.

use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::ConnectInfo;
use axum::http::request::Parts;
use redis::aio::ConnectionManager;
use tracing::warn;

use crate::error::ApiError;
use crate::state::AppState;

const LUA: &str = r#"
local n = redis.call('INCR', KEYS[1])
if n == 1 then
  redis.call('EXPIRE', KEYS[1], tonumber(ARGV[1]))
end
return n
"#;

/// Client IP for login buckets.
pub fn client_ip(parts: &Parts, trusted_proxies: &[String]) -> String {
    client_ip_from_headers(&parts.headers, &parts.extensions, trusted_proxies)
}

/// Same as `client_ip` without `Parts`.
pub fn client_ip_from_headers(
    headers: &axum::http::HeaderMap,
    extensions: &axum::http::Extensions,
    trusted_proxies: &[String],
) -> String {
    let peer = extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    let peer = peer.unwrap_or_else(|| IpAddr::from([127, 0, 0, 1]));
    if peer_trusted(peer, trusted_proxies)
        && let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok())
    {
        let first = xff.split(',').next().unwrap_or("").trim();
        if !first.is_empty() {
            return first.to_string();
        }
    }
    peer.to_string()
}

fn peer_trusted(peer: IpAddr, cidrs: &[String]) -> bool {
    cidrs.iter().any(|c| cidr_contains(c, peer))
}

fn cidr_contains(spec: &str, ip: IpAddr) -> bool {
    let (net, bits) = match spec.split_once('/') {
        Some((n, b)) => (n, b.parse::<u32>().unwrap_or(32)),
        None => (spec, if spec.contains(':') { 128 } else { 32 }),
    };
    let Ok(net_ip) = IpAddr::from_str(net) else {
        return false;
    };
    match (net_ip, ip) {
        (IpAddr::V4(a), IpAddr::V4(b)) => {
            let shift = 32u32.saturating_sub(bits.min(32));
            let mask = if shift >= 32 { 0 } else { !0u32 << shift };
            (u32::from(a) & mask) == (u32::from(b) & mask)
        }
        (IpAddr::V6(a), IpAddr::V6(b)) => a == b,
        _ => false,
    }
}

/// Hit a bucket; `Err` is 429. Redis errors fail open.
pub async fn hit(
    state: &AppState,
    bucket: &str,
    id: &str,
    limit: i64,
    window_secs: i64,
) -> Result<(), ApiError> {
    if !state.cfg.rate_limit_enabled {
        return Ok(());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let window = now / window_secs;
    let key = format!("orb:rl:{bucket}:{id}:{window}");
    let retry_after = ((window + 1) * window_secs - now).max(1) as u64;
    let local_key = format!("{bucket}:{id}:{window}");
    prune_stale_windows(&state.rate_local, window, 4096);
    let local_n = {
        let mut e = state.rate_local.entry(local_key).or_insert(0);
        *e += 1;
        *e
    };
    if local_n > limit {
        return Err(ApiError::RateLimited { retry_after });
    }
    match incr_expire(&mut state.redis.clone(), &key, window_secs).await {
        Ok(n) if n > limit => Err(ApiError::RateLimited { retry_after }),
        Ok(_) => Ok(()),
        Err(e) => interpret_redis_err(e, state.cfg.rate_limit_fail_open),
    }
}

static LAST_FAIL_OPEN_WARN: AtomicI64 = AtomicI64::new(0);

pub(crate) fn interpret_redis_err(
    e: redis::RedisError,
    fail_open: bool,
) -> Result<(), ApiError> {
    if fail_open {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let prev = LAST_FAIL_OPEN_WARN.load(Ordering::Relaxed);
        if now.saturating_sub(prev) >= 60
            && LAST_FAIL_OPEN_WARN
                .compare_exchange(prev, now, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            warn!(error = %e, "rate limit redis failed; failing open");
        }
        return Ok(());
    }
    warn!(error = %e, "rate limit redis failed; failing closed");
    Err(ApiError::RateLimited { retry_after: 1 })
}

async fn incr_expire(
    redis: &mut ConnectionManager,
    key: &str,
    window_secs: i64,
) -> Result<i64, redis::RedisError> {
    redis::cmd("EVAL")
        .arg(LUA)
        .arg(1)
        .arg(key)
        .arg(window_secs)
        .query_async(redis)
        .await
}

/// Drop in-process counters from previous windows so FLUSHALL+time cannot leak RAM.
pub(crate) fn prune_stale_windows(
    map: &dashmap::DashMap<String, i64>,
    window: i64,
    cap: usize,
) {
    if map.len() <= cap {
        return;
    }
    let suffix = format!(":{window}");
    map.retain(|k, _| k.ends_with(&suffix));
}

/// Login buckets (defaults 10/email/min and 30/IP/min; `ORB_RATE_LIMIT_LOGIN_*`).
pub async fn login_buckets(state: &AppState, email: &str, ip: &str) -> Result<(), ApiError> {
    let rl = &state.cfg.rate_limits;
    hit(
        state,
        "login_email",
        &email.to_lowercase(),
        rl.login_email,
        rl.window_secs,
    )
    .await?;
    hit(state, "login_ip", ip, rl.login_ip, rl.window_secs).await
}

#[cfg(test)]
mod fail_open_tests {
    use super::interpret_redis_err;

    #[test]
    fn redis_error_is_fail_open() {
        let err = redis::RedisError::from((redis::ErrorKind::Io, "down"));
        assert!(interpret_redis_err(err, true).is_ok());
    }

    #[test]
    fn redis_error_is_fail_closed() {
        let err = redis::RedisError::from((redis::ErrorKind::Io, "down"));
        assert!(interpret_redis_err(err, false).is_err());
    }

    #[test]
    fn prune_stale_windows_keeps_current() {
        let map = dashmap::DashMap::new();
        map.insert("ip:a:1".into(), 1);
        map.insert("login_email:x:2".into(), 4);
        super::prune_stale_windows(&map, 2, 0);
        assert_eq!(map.len(), 1);
        assert_eq!(*map.get("login_email:x:2").unwrap(), 4);
    }
}
