//! `orbiteusd` CLI — HTTP + migrate + operator commands.

#![forbid(unsafe_code)]

use anyhow::Context;
use clap::{Parser, Subcommand};
use orbiteusd::{init, serve, tenants};

/// Orbiteus kernel.
#[derive(Parser, Debug)]
#[command(name = "orbiteusd", version, about = "Orbiteus kernel")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Write `app.toml` (white-label identity).
    Init {
        /// Application display name.
        #[arg(long)]
        name: String,
        /// URL slug; default derived from `--name`.
        #[arg(long)]
        slug: Option<String>,
        /// Overwrite an existing `app.toml`.
        #[arg(long)]
        force: bool,
        /// Path to write (default `./app.toml`).
        #[arg(long, default_value = "app.toml")]
        path: std::path::PathBuf,
    },
    /// Apply kernel migrations.
    Migrate,
    /// Validate modules (TOML + object tables).
    Check,
    /// Drop Cargo `target/` layers when they exceed `ORB_BUILD_CACHE_MAX_GB`.
    PruneBuildCache {
        /// Override `target/` (default: workspace `target/` or `CARGO_TARGET_DIR`).
        #[arg(long)]
        target_dir: Option<std::path::PathBuf>,
    },
    /// Serve HTTP + background loops.
    Serve,
    /// Create a tenant.
    CreateTenant {
        #[arg(long)]
        slug: String,
        #[arg(long)]
        name: String,
    },
    /// List tenants.
    ListTenants,
    /// Create a superadmin (password from stdin).
    CreateAdmin {
        #[arg(long)]
        tenant: String,
        #[arg(long)]
        email: String,
        /// Display name (defaults to email).
        #[arg(long)]
        name: Option<String>,
    },
    /// Outbox drain + prune (no HTTP).
    Worker,
    /// Re-encrypt connector secrets with the current `ORB_SECRETS_KEY`.
    RotateSecrets,
    /// Audit operators.
    Audit {
        #[command(subcommand)]
        command: AuditCommand,
    },
    /// Knowledge operators.
    Knowledge {
        #[command(subcommand)]
        command: KnowledgeCommand,
    },
    /// Generate a module SQL migration from TOML vs catalog.
    MakeMigration {
        /// Module name.
        module: String,
        /// File slug.
        #[arg(long)]
        name: String,
    },
    /// Apply module seeds for a tenant.
    Seed {
        #[arg(long)]
        tenant: String,
        #[arg(long)]
        demo: bool,
    },
    /// Import tenants/users/roles from a previous Orbiteus database URL.
    ImportV1 {
        #[arg(long)]
        from: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        map: Option<std::path::PathBuf>,
    },
}

#[derive(Subcommand, Debug)]
enum AuditCommand {
    /// Apply retention now.
    Prune {
        /// Tenant slug; omit = all tenants with a setting.
        #[arg(long)]
        tenant: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum KnowledgeCommand {
    /// Enqueue document ingest.
    Reindex {
        #[arg(long)]
        tenant: Option<String>,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        stale: bool,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    load_dotenv();
    let cli = Cli::parse();
    match cli.command {
        Command::Init {
            name,
            slug,
            force,
            path,
        } => init::run(&path, &name, slug.as_deref(), force),
        Command::Migrate => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            serve::init_tracing(&cfg);
            orbiteusd::build_cache::maybe_prune_lifecycle();
            serve::migrate(&cfg).await
        }
        Command::Check => {
            orbiteusd::build_cache::maybe_prune_lifecycle();
            orbiteusd::modules_check::run().await
        }
        Command::PruneBuildCache { target_dir } => {
            let report = orbiteusd::build_cache::run(target_dir.as_deref())?;
            println!(
                "build-cache: {} → {} bytes",
                report.before_bytes, report.after_bytes
            );
            for a in report.actions {
                println!("  {a}");
            }
            Ok(())
        }
        Command::Serve => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            serve::init_tracing(&cfg);
            orbiteusd::build_cache::maybe_prune_lifecycle();
            serve::run(cfg).await
        }
        Command::CreateTenant { slug, name } => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            tenants::create(&cfg, &slug, &name).await
        }
        Command::ListTenants => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            tenants::list(&cfg).await
        }
        Command::CreateAdmin {
            tenant,
            email,
            name,
        } => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            tenants::create_admin(&cfg, &tenant, &email, name.as_deref()).await
        }
        Command::Worker => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            serve::init_tracing(&cfg);
            orbiteusd::build_cache::maybe_prune_lifecycle();
            orbiteusd::worker::run(cfg).await
        }
        Command::RotateSecrets => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            serve::init_tracing(&cfg);
            orbiteusd::rotate_secrets::run(&cfg).await
        }
        Command::Audit { command } => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            match command {
                AuditCommand::Prune { tenant } => {
                    orbiteusd::worker::prune_cli(&cfg, tenant.as_deref()).await
                }
            }
        }
        Command::Knowledge { command } => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            match command {
                KnowledgeCommand::Reindex { tenant, all, stale } => {
                    orbiteusd::knowledge_cli::reindex(&cfg, tenant.as_deref(), all, stale).await
                }
            }
        }
        Command::MakeMigration { module, name } => {
            orbiteusd::make_migration::run(&module, &name).await
        }
        Command::Seed { tenant, demo } => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            orbiteusd::seed::run(&cfg, &tenant, demo).await
        }
        Command::ImportV1 { from, dry_run, map } => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            orbiteusd::import_v1::run(&cfg, &from, dry_run, map.as_deref()).await
        }
    }
}

fn load_dotenv() {
    let env = std::env::var("ORB_ENV").unwrap_or_else(|_| "development".into());
    if env == "development" {
        let _ = dotenvy::dotenv();
    }
}
