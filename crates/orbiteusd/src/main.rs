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
    /// Validate modules (stub until T08).
    Check,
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
            serve::migrate(&cfg).await
        }
        Command::Check => {
            println!("check: ok (module validation lands in T08)");
            Ok(())
        }
        Command::Serve => {
            let cfg = orbiteus_core::Config::from_env().context("config")?;
            serve::init_tracing(&cfg);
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
    }
}

fn load_dotenv() {
    let env = std::env::var("ORB_ENV").unwrap_or_else(|_| "development".into());
    if env == "development" {
        let _ = dotenvy::dotenv();
    }
}
