//! Apply `modules/<name>/seed/*.toml`.

use anyhow::{Context, Result};
use orbiteus_core::Config;
use orbiteus_modules::ModuleRegistry;
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;

#[derive(Deserialize)]
struct SeedFile {
    #[serde(default)]
    record: Vec<SeedRecord>,
}

#[derive(Deserialize)]
struct SeedRecord {
    key: String,
    #[serde(flatten)]
    fields: toml::Table,
}

/// Apply seeds for one tenant slug.
pub async fn run(cfg: &Config, tenant: &str, demo: bool) -> Result<()> {
    let pool =
        orbiteus_store::connect_sqlx(&cfg.database_url, cfg.database_max_connections).await?;
    let registry = ModuleRegistry::load(&cfg.modules_path, cfg.modules_enabled.as_deref())?;
    let tid: Uuid = sqlx::query("SELECT id FROM kernel_tenants WHERE slug = $1")
        .bind(tenant)
        .fetch_optional(&pool)
        .await?
        .ok_or_else(|| anyhow::anyhow!("unknown tenant `{tenant}`"))?
        .try_get("id")?;
    apply_for_tenant(&pool, &registry, tid, demo).await?;
    println!("seeded {tenant}");
    Ok(())
}

/// Insert-only seeds (existing source_id kept).
pub async fn apply_for_tenant(
    pool: &sqlx::PgPool,
    registry: &ModuleRegistry,
    tenant_id: Uuid,
    demo: bool,
) -> Result<()> {
    for name in &registry.order {
        let m = &registry.modules[name];
        let dir = m.root.join("seed");
        let mut files = Vec::new();
        collect_toml(&dir, &mut files)?;
        if demo {
            collect_toml(&dir.join("demo"), &mut files)?;
        }
        files.sort();
        let mut n = 0i64;
        for path in files {
            let raw = std::fs::read_to_string(&path)?;
            let parsed: SeedFile =
                toml::from_str(&raw).with_context(|| path.display().to_string())?;
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("object");
            let object = stem.split('_').next_back().unwrap_or(stem);
            let Some(model) = m.models.iter().find(|o| o.object == object) else {
                continue;
            };
            let table = orbiteus_modules::table_name(name, &model.object);
            for rec in parsed.record {
                let exists: (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(format!(
                    "SELECT count(*) FROM {table} WHERE tenant_id = $1 AND source_system = 'seed' AND source_id = $2"
                )))
                .bind(tenant_id)
                .bind(&rec.key)
                .fetch_one(pool)
                .await?;
                if exists.0 > 0 {
                    continue;
                }
                let id = orbiteus_core::new_id();
                let title_col = model.title_field.as_str();
                if !orbiteus_store::objects::ident_ok(title_col) {
                    continue;
                }
                let title_val = rec
                    .fields
                    .get(title_col)
                    .map(toml_to_text)
                    .unwrap_or_default();
                sqlx::query(sqlx::AssertSqlSafe(format!(
                    "INSERT INTO {table} (id, tenant_id, source_system, source_id, {title_col}) VALUES ($1,$2,'seed',$3,$4)"
                )))
                .bind(id)
                .bind(tenant_id)
                .bind(&rec.key)
                .bind(&title_val)
                .execute(pool)
                .await?;
                n += 1;
                for (k, v) in rec.fields {
                    if k == "key" || k == "sequence" || k == title_col {
                        continue;
                    }
                    if !orbiteus_store::objects::ident_ok(&k) {
                        continue;
                    }
                    sqlx::query(sqlx::AssertSqlSafe(format!(
                        "UPDATE {table} SET {k} = $2 WHERE id = $1"
                    )))
                    .bind(id)
                    .bind(toml_to_text(&v))
                    .execute(pool)
                    .await
                    .with_context(|| format!("seed field {table}.{k}"))?;
                    n += 1;
                }
            }
        }
        if n > 0 {
            tracing::info!(module = %name, rows = n, "seeded");
        }
    }
    let _ = demo;
    Ok(())
}

fn collect_toml(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        if p.extension().and_then(|s| s.to_str()) == Some("toml") {
            out.push(p);
        }
    }
    Ok(())
}

fn toml_to_text(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        toml::Value::Integer(i) => i.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        other => other.to_string(),
    }
}

/// Called from create-tenant.
pub async fn apply_new_tenant(pool: &sqlx::PgPool, cfg: &Config, tenant_id: Uuid) -> Result<()> {
    let registry = ModuleRegistry::load(&cfg.modules_path, cfg.modules_enabled.as_deref())?;
    apply_for_tenant(pool, &registry, tenant_id, false).await
}
