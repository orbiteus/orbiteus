//! Tenant and admin CLI.

use anyhow::{Context, bail};
use orbiteus_core::{Config, new_id};
use secrecy::ExposeSecret;
use sqlx::{PgPool, Row};

use crate::init::validate_slug;
use crate::password::hash_password;

async fn pool(cfg: &Config) -> anyhow::Result<PgPool> {
    orbiteus_store::connect_sqlx(&cfg.database_url, cfg.database_max_connections)
        .await
        .map_err(Into::into)
}

/// Insert `kernel_tenants` row; prints id.
pub async fn create(cfg: &Config, slug: &str, name: &str) -> anyhow::Result<()> {
    let pool = pool(cfg).await?;
    let id = create_on(&pool, slug, name).await?;
    if let Err(e) = crate::seed::apply_new_tenant(&pool, cfg, id).await {
        tracing::warn!(error = %e, "seed after create-tenant skipped");
    }
    println!("{id}");
    Ok(())
}

/// Insert tenant; returns id.
pub async fn create_on(pool: &PgPool, slug: &str, name: &str) -> anyhow::Result<uuid::Uuid> {
    validate_slug(slug)?;
    if name.trim().is_empty() {
        bail!("--name must be non-empty");
    }
    let id = new_id();
    let res = sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(slug)
        .bind(name)
        .execute(pool)
        .await;
    match res {
        Ok(_) => Ok(id),
        Err(sqlx::Error::Database(err)) if err.is_unique_violation() => {
            bail!("tenant slug `{slug}` already exists");
        }
        Err(e) => Err(e.into()),
    }
}

/// Print slug, name, active, user count.
pub async fn list(cfg: &Config) -> anyhow::Result<()> {
    let pool = pool(cfg).await?;
    let rows = sqlx::query(
        r#"
        SELECT t.slug, t.name, t.active, count(u.id) AS users
        FROM kernel_tenants t
        LEFT JOIN kernel_users u ON u.tenant_id = t.id
        GROUP BY t.id
        ORDER BY t.slug
        "#,
    )
    .fetch_all(&pool)
    .await?;
    for row in rows {
        let slug: String = row.try_get("slug")?;
        let name: String = row.try_get("name")?;
        let active: bool = row.try_get("active")?;
        let users: i64 = row.try_get("users")?;
        println!("{slug}\t{name}\t{active}\t{users}");
    }
    Ok(())
}

/// Create superadmin; password from stdin (single line).
pub async fn create_admin(
    cfg: &Config,
    tenant_slug: &str,
    email: &str,
    display_name: Option<&str>,
) -> anyhow::Result<()> {
    let mut password = String::new();
    std::io::stdin()
        .read_line(&mut password)
        .context("read password from stdin")?;
    let password = password.trim();
    let pool = pool(cfg).await?;
    let id = create_admin_on(&pool, tenant_slug, email, display_name, password).await?;
    println!("{id}");
    Ok(())
}

/// Create superadmin on an existing pool.
pub async fn create_admin_on(
    pool: &PgPool,
    tenant_slug: &str,
    email: &str,
    display_name: Option<&str>,
    password: &str,
) -> anyhow::Result<uuid::Uuid> {
    let tenant_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM kernel_tenants WHERE slug = $1")
        .bind(tenant_slug)
        .fetch_optional(pool)
        .await?
        .with_context(|| format!("unknown tenant `{tenant_slug}`"))?;
    let hash = hash_password(password)?;
    let id = new_id();
    let name = display_name.unwrap_or(email);
    sqlx::query(
        r#"
        INSERT INTO kernel_users (id, tenant_id, email, name, password_hash, is_superadmin)
        VALUES ($1, $2, $3, $4, $5, true)
        "#,
    )
    .bind(id)
    .bind(tenant_id)
    .bind(email)
    .bind(name)
    .bind(&hash)
    .execute(pool)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(err) if err.is_unique_violation() => {
            anyhow::anyhow!("email `{email}` already exists")
        }
        _ => e.into(),
    })?;
    Ok(id)
}

/// Used by serve bootstrap; `ExposeSecret` only here.
pub(crate) fn bootstrap_password(cfg: &Config) -> Option<String> {
    cfg.bootstrap_password
        .as_ref()
        .map(|s| s.expose_secret().to_string())
}
