//! `orbiteusd make-migration`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use orbiteus_modules::{CatalogColumn, ModuleRegistry, migration_plan, table_name};
/// Diff module models vs Postgres and write the next `NNNN_<name>.sql`.
pub async fn run(module: &str, name: &str) -> Result<()> {
    let path =
        PathBuf::from(std::env::var("ORB_MODULES_PATH").unwrap_or_else(|_| "./modules".into()));
    let registry = ModuleRegistry::load(&path, None)?;
    let loaded = registry
        .modules
        .get(module)
        .with_context(|| format!("unknown module `{module}`"))?;
    let url = std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .context("DATABASE_URL required")?;
    let pool = orbiteus_store::connect_sqlx(&url, 5).await?;
    let mut catalog = BTreeMap::new();
    for model in &loaded.models {
        let table = table_name(module, &model.object);
        let rows: Vec<(String, String)> = sqlx::query_as(
            r#"
            SELECT column_name, udt_name
            FROM information_schema.columns
            WHERE table_schema = 'public' AND table_name = $1
            "#,
        )
        .bind(&table)
        .fetch_all(&pool)
        .await?;
        if !rows.is_empty() {
            catalog.insert(
                table,
                rows.into_iter()
                    .map(|(name, udt)| CatalogColumn { name, udt })
                    .collect(),
            );
        }
    }
    let plan =
        migration_plan(module, &loaded.models, &catalog).map_err(|e| anyhow::anyhow!("{e}"))?;
    for w in &plan.warnings {
        eprintln!("warning: {w}");
    }
    let sql = plan.sql.trim().to_string();
    if sql.is_empty() {
        println!("no changes");
        return Ok(());
    }
    let dir = path.join(module).join("migrations");
    std::fs::create_dir_all(&dir)?;
    let next = next_version(&dir)?;
    let slug = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>();
    let file = dir.join(format!("{next:04}_{slug}.sql"));
    std::fs::write(&file, format!("{sql}\n"))?;
    println!("{}", file.display());
    Ok(())
}

fn next_version(dir: &std::path::Path) -> Result<i32> {
    let mut max = 0i32;
    if dir.exists() {
        for e in std::fs::read_dir(dir)? {
            let n = e?.file_name().to_string_lossy().to_string();
            if n.len() >= 4
                && let Ok(v) = n[..4].parse::<i32>()
            {
                max = max.max(v);
            }
        }
    }
    if max >= 9999 {
        bail!("migration version overflow");
    }
    Ok(max + 1)
}
