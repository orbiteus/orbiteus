//! `orbiteusd serve` and `migrate`.

use std::sync::Arc;

use anyhow::{Context as _, bail};
use orbiteus_core::Config;
use orbiteus_http::{AppState, connect_redis, router};
use orbiteus_modules::ModuleRegistry;
use orbiteus_rbac::PolicySet;
use orbiteus_store::migrate::{self as store_migrate};
use tracing_subscriber::EnvFilter;

use crate::bootstrap;

/// JSON logs (`tracing-subscriber`).
pub fn init_tracing(cfg: &Config) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&cfg.log_level));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .json()
        .try_init();
}

/// Apply pending kernel migrations.
pub async fn migrate(cfg: &Config) -> anyhow::Result<()> {
    let pool =
        orbiteus_store::connect_sqlx(&cfg.database_url, cfg.database_max_connections).await?;
    let dirs = crate::modules_check::dirs_for(cfg).context("modules")?;
    let report = store_migrate::run(&pool, &dirs).await?;
    tracing::info!(applied = report.applied.len(), "migrate finished");
    for row in &report.applied {
        println!("applied {}/{:04}_{}", row.source, row.version, row.name);
    }
    if report.applied.is_empty() {
        println!("migrate: already up to date");
    }
    Ok(())
}

/// Exit non-zero when kernel SQL has not been applied.
pub fn refuse_if_pending(pending: usize) -> anyhow::Result<()> {
    if pending > 0 {
        bail!("refusing to serve: {pending} pending migration(s); run `orbiteusd migrate` first");
    }
    Ok(())
}

/// Bind HTTP; refuse to start with pending migrations.
pub async fn run(cfg: Config) -> anyhow::Result<()> {
    let sqlx =
        orbiteus_store::connect_sqlx(&cfg.database_url, cfg.database_max_connections).await?;
    let dirs = crate::modules_check::dirs_for(&cfg).context("modules")?;
    let pending = store_migrate::pending(&sqlx, &dirs).await?;
    refuse_if_pending(pending.len())?;
    let db = orbiteus_store::connect_sea(&cfg.database_url, cfg.database_max_connections).await?;
    let redis = connect_redis(&cfg.redis_url)
        .await
        .with_context(|| format!("redis {}", cfg.redis_url))?;
    bootstrap::maybe_bootstrap(&cfg, &sqlx).await?;
    let registry = ModuleRegistry::load(&cfg.modules_path, cfg.modules_enabled.as_deref())
        .context("load modules")?;
    let _ = PolicySet::from_registry(&registry).context("compile rbac")?;
    let sqlx_cleanup = sqlx.clone();
    let state = AppState::with_registry(Arc::new(cfg.clone()), db, sqlx, redis, Arc::new(registry));
    state.role_cache.spawn_subscriber(cfg.redis_url.clone());
    tokio::spawn(async move {
        let mut iv = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            iv.tick().await;
            if let Err(e) = orbiteus_store::idempotency::cleanup_expired(&sqlx_cleanup).await {
                tracing::warn!(error = %e, "idempotency cleanup failed");
            }
        }
    });
    crate::worker::spawn_loops(
        state.sqlx.clone(),
        state.redis.clone(),
        crate::worker::mail_from_config(&cfg),
        crate::worker::ConnectorRuntime {
            cfg: std::sync::Arc::new(cfg.clone()),
            modules: state.registry.clone(),
            connectors: state.connectors.clone(),
            http: state.http.clone(),
            policies: state.policies.clone(),
            handlers: state.handlers.clone(),
            redis: state.redis.clone(),
        },
    );
    let app = router(state);
    let listener = tokio::net::TcpListener::bind(&cfg.bind)
        .await
        .with_context(|| cfg.bind.clone())?;
    tracing::info!(bind = %cfg.bind, "orbiteusd listening");
    axum::serve(listener, app).await.context("http server")?;
    Ok(())
}
