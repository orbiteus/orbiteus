//! First-boot tenant + admin from `ORB_BOOTSTRAP_*`.

use anyhow::Context;
use orbiteus_core::Config;
use sqlx::PgPool;

use crate::tenants;

/// If no users exist and bootstrap env is set, create tenant + superadmin.
pub async fn maybe_bootstrap(cfg: &Config, pool: &PgPool) -> anyhow::Result<()> {
    let Some(email) = cfg.bootstrap_email.as_deref() else {
        return Ok(());
    };
    let Some(password) = tenants::bootstrap_password(cfg) else {
        return Ok(());
    };
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_users")
        .fetch_one(pool)
        .await?;
    if n > 0 {
        return Ok(());
    }
    let slug = &cfg.bootstrap_tenant_slug;
    let exists: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM kernel_tenants WHERE slug = $1")
            .bind(slug)
            .fetch_optional(pool)
            .await?;
    if exists.is_none() {
        tenants::create_on(pool, slug, slug)
            .await
            .context("bootstrap tenant")?;
    }
    tenants::create_admin_on(pool, slug, email, Some("Bootstrap admin"), &password)
        .await
        .context("bootstrap admin")?;
    tracing::info!(tenant = %slug, email, "bootstrap admin created");
    Ok(())
}
