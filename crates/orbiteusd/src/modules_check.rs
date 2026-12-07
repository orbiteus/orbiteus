//! `orbiteusd check`: registry + optional Postgres column types (rule 3).

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::{Result, bail};
use orbiteus_actions::HandlerRegistry;
use orbiteus_core::Config;
use orbiteus_modules::{ModuleError, ModuleRegistry, postgres_udt, system_columns, table_name};
use sqlx::PgPool;
use sqlx::Row;

/// Load modules from env; table check when a database URL is set.
pub async fn run() -> Result<()> {
    let path =
        PathBuf::from(std::env::var("ORB_MODULES_PATH").unwrap_or_else(|_| "./modules".into()));
    let enabled = std::env::var("ORB_MODULES_ENABLED").ok().map(|s| {
        s.split(',')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
    });
    let registry = ModuleRegistry::load(&path, enabled.as_deref())?;
    let handlers = HandlerRegistry::product();
    verify_compiled_handlers(&registry, &handlers)?;
    let db = std::env::var("DATABASE_URL").or_else(|_| std::env::var("ORB_DATABASE_URL"));
    if let Ok(url) = db {
        let pool = orbiteus_store::connect_sqlx(&url, 5).await?;
        check_tables(&pool, &registry).await?;
    } else if registry.modules.values().any(|m| !m.models.is_empty()) {
        bail!("DATABASE_URL is required to check object tables");
    }
    println!("check: ok ({} modules)", registry.order.len());
    let paths = handlers.paths();
    if paths.is_empty() {
        println!("module handlers: (none)");
    } else {
        println!("module handlers:");
        for p in paths {
            println!("  {p}");
        }
    }
    Ok(())
}

/// Rule 5: every `module:` path is compiled into this binary.
pub fn verify_compiled_handlers(
    registry: &ModuleRegistry,
    handlers: &HandlerRegistry,
) -> Result<()> {
    for name in &registry.order {
        let Some(module) = registry.modules.get(name) else {
            continue;
        };
        for a in &module.actions.action {
            if let Some(path) = a.handler.strip_prefix("module:")
                && !handlers.contains_path(path)
            {
                bail!(
                    "action `{}` handler `{}` is not compiled into the kernel",
                    a.id,
                    a.handler
                );
            }
        }
    }
    Ok(())
}

/// Kernel + module SQL dirs for `migrate` / `serve`.
pub fn dirs_for(cfg: &Config) -> Result<orbiteus_store::migrate::MigrationDirs, ModuleError> {
    let registry = ModuleRegistry::load(&cfg.modules_path, cfg.modules_enabled.as_deref())?;
    Ok(orbiteus_store::migrate::MigrationDirs::from_crate_dir()
        .with_modules(registry.migration_dirs()))
}

/// Rule 3: `m_*` tables exist with system + declared columns of mapped types.
pub async fn check_tables(pool: &PgPool, registry: &ModuleRegistry) -> Result<(), ModuleError> {
    for name in &registry.order {
        let Some(module) = registry.modules.get(name) else {
            continue;
        };
        for model in &module.models {
            let table = table_name(name, &model.object);
            let cols = load_columns(pool, &table)
                .await
                .map_err(|e| ModuleError::Schema {
                    table: table.clone(),
                    message: e.to_string(),
                })?;
            if cols.is_empty() {
                return Err(ModuleError::Schema {
                    table: table.clone(),
                    message: "does not exist".into(),
                });
            }
            for sys in system_columns() {
                if !cols.contains_key(*sys) {
                    return Err(ModuleError::Schema {
                        table: table.clone(),
                        message: format!("missing system column `{sys}`"),
                    });
                }
            }
            for f in &model.field {
                let Some(udt) = cols.get(&f.name) else {
                    return Err(ModuleError::Schema {
                        table: table.clone(),
                        message: format!("missing column `{}`", f.name),
                    });
                };
                let expect = postgres_udt(f.ty);
                if udt != expect {
                    return Err(ModuleError::Schema {
                        table: table.clone(),
                        message: format!(
                            "column `{}` has type `{udt}`, expected `{expect}`",
                            f.name
                        ),
                    });
                }
            }
        }
    }
    Ok(())
}

async fn load_columns(pool: &PgPool, table: &str) -> Result<HashMap<String, String>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT column_name, udt_name
        FROM information_schema.columns
        WHERE table_schema = 'public' AND table_name = $1
        "#,
    )
    .bind(table)
    .fetch_all(pool)
    .await?;
    let mut map = HashMap::new();
    for row in rows {
        let name: String = row.try_get("column_name")?;
        let udt: String = row.try_get("udt_name")?;
        map.insert(name, udt);
    }
    Ok(map)
}
