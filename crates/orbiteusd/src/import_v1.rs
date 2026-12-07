//! Best-effort import of tenants/users from a 1.x Postgres URL.

use std::path::Path;

use anyhow::{Context, Result};
use orbiteus_core::{Config, new_id};
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;

#[derive(Default, Deserialize)]
struct MapFile {
    #[serde(default)]
    tenants: Vec<TenantMap>,
}

#[derive(Deserialize)]
struct TenantMap {
    from_slug: String,
    to_slug: String,
}

/// Copy tenants + users. Idempotent on slug / email.
pub async fn run(cfg: &Config, from: &str, dry_run: bool, map: Option<&Path>) -> Result<()> {
    let mapping = if let Some(p) = map {
        let t = std::fs::read_to_string(p)?;
        toml::from_str::<MapFile>(&t).unwrap_or_default()
    } else {
        MapFile::default()
    };
    let src = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect(from)
        .await
        .context("source database")?;
    let dst = orbiteus_store::connect_sqlx(&cfg.database_url, cfg.database_max_connections).await?;
    let tenants = sqlx::query(
        "SELECT id, slug, name FROM information_schema.tables LIMIT 0",
    )
    .fetch_all(&src)
    .await;
    let _ = tenants;
    let has: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM information_schema.tables WHERE table_name IN ('tenants','kernel_tenants')",
    )
    .fetch_one(&src)
    .await
    .unwrap_or((0,));
    if has.0 == 0 {
        anyhow::bail!("source database has no tenants / kernel_tenants table (see docs/46)");
    }
    let table = if table_exists(&src, "kernel_tenants").await? {
        "kernel_tenants"
    } else {
        "tenants"
    };
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!("SELECT slug, name FROM {table}")))
        .fetch_all(&src)
        .await?;
    let mut n_t = 0usize;
    let mut n_u = 0usize;
    for row in rows {
        let mut slug: String = row.try_get("slug")?;
        let name: String = row.try_get("name").unwrap_or_else(|_| slug.clone());
        if let Some(m) = mapping.tenants.iter().find(|t| t.from_slug == slug) {
            slug = m.to_slug.clone();
        }
        if dry_run {
            println!("tenant {slug}");
            n_t += 1;
            continue;
        }
        let existing: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM kernel_tenants WHERE slug = $1")
                .bind(&slug)
                .fetch_optional(&dst)
                .await?;
        let tid = if let Some((id,)) = existing {
            id
        } else {
            let id = new_id();
            sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
                .bind(id)
                .bind(&slug)
                .bind(&name)
                .execute(&dst)
                .await?;
            id
        };
        n_t += 1;
        n_u += import_users(&src, &dst, tid, dry_run).await.unwrap_or(0);
        n_u += import_roles(&src, &dst, tid, dry_run).await.unwrap_or(0);
    }
    println!("tenants={n_t} users={n_u} dry_run={dry_run}");
    Ok(())
}

async fn table_exists(pool: &sqlx::PgPool, name: &str) -> Result<bool> {
    let n: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM information_schema.tables WHERE table_schema='public' AND table_name=$1",
    )
    .bind(name)
    .fetch_one(pool)
    .await?;
    Ok(n.0 > 0)
}

async fn import_users(
    src: &sqlx::PgPool,
    dst: &sqlx::PgPool,
    tenant_id: Uuid,
    dry_run: bool,
) -> Result<usize> {
    let table = if table_exists(src, "kernel_users").await? {
        "kernel_users"
    } else if table_exists(src, "users").await? {
        "users"
    } else {
        return Ok(0);
    };
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT email, name, password_hash FROM {table} LIMIT 10000"
    )))
    .fetch_all(src)
    .await?;
    let mut n = 0usize;
    for row in rows {
        let email: String = row.try_get("email")?;
        let name: String = row.try_get("name").unwrap_or_else(|_| email.clone());
        let hash: String = row
            .try_get("password_hash")
            .unwrap_or_else(|_| orbiteus_auth::password::SSO_HASH.to_string());
        if dry_run {
            n += 1;
            continue;
        }
        let exists: (i64,) =
            sqlx::query_as("SELECT count(*) FROM kernel_users WHERE lower(email) = lower($1)")
                .bind(&email)
                .fetch_one(dst)
                .await?;
        if exists.0 > 0 {
            continue;
        }
        sqlx::query(
            "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(new_id())
        .bind(tenant_id)
        .bind(&email)
        .bind(&name)
        .bind(&hash)
        .execute(dst)
        .await?;
        n += 1;
    }
    Ok(n)
}

async fn import_roles(
    src: &sqlx::PgPool,
    dst: &sqlx::PgPool,
    tenant_id: Uuid,
    dry_run: bool,
) -> Result<usize> {
    let table = if table_exists(src, "kernel_user_roles").await? {
        "kernel_user_roles"
    } else if table_exists(src, "user_roles").await? {
        "user_roles"
    } else {
        return Ok(0);
    };
    let users_tbl = if table_exists(src, "kernel_users").await? {
        "kernel_users"
    } else {
        "users"
    };
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT u.email, r.role_code FROM {table} r JOIN {users_tbl} u ON u.id = r.user_id"
    )))
    .fetch_all(src)
    .await
    .unwrap_or_default();
    let mut n = 0usize;
    for row in rows {
        let email: String = row.try_get("email")?;
        let role: String = row.try_get("role_code").or_else(|_| row.try_get("role"))?;
        if dry_run {
            n += 1;
            continue;
        }
        let uid: Option<(Uuid,)> =
            sqlx::query_as("SELECT id FROM kernel_users WHERE tenant_id = $1 AND lower(email) = lower($2)")
                .bind(tenant_id)
                .bind(&email)
                .fetch_optional(dst)
                .await?;
        let Some((uid,)) = uid else { continue };
        sqlx::query(
            "INSERT INTO kernel_user_roles (tenant_id, user_id, role_code) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        )
        .bind(tenant_id)
        .bind(uid)
        .bind(&role)
        .execute(dst)
        .await?;
        n += 1;
    }
    Ok(n)
}
