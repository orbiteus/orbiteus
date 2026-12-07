//! Kernel/module SQL migration runner (chapter 17).

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};

use crate::error::StoreError;

/// Postgres advisory lock key for the migrate command.
pub const ADVISORY_LOCK_KEY: i64 = 728_311;

const BOOTSTRAP_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS kernel_schema_migrations (
  source      text        NOT NULL,
  version     integer     NOT NULL,
  name        text        NOT NULL,
  checksum    text        NOT NULL,
  applied_at  timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (source, version)
);
"#;

/// Directories of `NNNN_name.sql` files.
#[derive(Debug, Clone)]
pub struct MigrationDirs {
    /// Kernel SQL (`crates/orbiteus-store/migrations`).
    pub kernel: PathBuf,
    /// `(module name, migrations dir)` in dependency order (T02: empty).
    pub modules: Vec<(String, PathBuf)>,
}

impl MigrationDirs {
    /// Kernel migrations only.
    pub fn kernel_only(kernel: impl Into<PathBuf>) -> Self {
        Self {
            kernel: kernel.into(),
            modules: Vec::new(),
        }
    }

    /// Kernel dir: `ORB_MIGRATIONS_PATH`, else this crate's `migrations/` (compile-time),
    /// else `/usr/share/orbiteus/migrations` (container image).
    pub fn from_crate_dir() -> Self {
        if let Ok(p) = std::env::var("ORB_MIGRATIONS_PATH") {
            return Self::kernel_only(p);
        }
        let compiled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");
        if compiled.is_dir() {
            return Self::kernel_only(compiled);
        }
        Self::kernel_only("/usr/share/orbiteus/migrations")
    }

    /// Attach module SQL directories (dependency order).
    pub fn with_modules(mut self, modules: Vec<(String, PathBuf)>) -> Self {
        self.modules = modules;
        self
    }
}

/// One applied (or would-apply) file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedMigration {
    /// `kernel` or module name.
    pub source: String,
    /// Numeric version.
    pub version: i32,
    /// Snake name from the filename.
    pub name: String,
}

/// Result of a migrate run.
#[derive(Debug, Clone, Default)]
pub struct MigrateReport {
    /// Files executed in this run (empty on a no-op).
    pub applied: Vec<AppliedMigration>,
}

#[derive(Debug, Clone)]
struct FileMig {
    source: String,
    version: i32,
    name: String,
    checksum: String,
    sql: String,
}

/// Apply pending migrations. Holds `pg_advisory_lock(728311)` for the whole run.
pub async fn run(pool: &PgPool, dirs: &MigrationDirs) -> Result<MigrateReport, StoreError> {
    let mut conn = pool.acquire().await?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(ADVISORY_LOCK_KEY)
        .execute(&mut *conn)
        .await?;
    let result = run_locked(pool, dirs).await;
    let unlock = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(ADVISORY_LOCK_KEY)
        .execute(&mut *conn)
        .await;
    match (result, unlock) {
        (Ok(report), Ok(_)) => Ok(report),
        (Err(e), _) => Err(e),
        (Ok(_), Err(e)) => Err(StoreError::Sqlx(e)),
    }
}

async fn run_locked(pool: &PgPool, dirs: &MigrationDirs) -> Result<MigrateReport, StoreError> {
    sqlx::raw_sql(BOOTSTRAP_SQL).execute(pool).await?;
    let files = collect_files(dirs)?;
    verify_checksums(pool, &files).await?;
    let mut report = MigrateReport::default();
    for file in files {
        if is_applied(pool, &file.source, file.version).await? {
            continue;
        }
        apply_one(pool, &file).await?;
        report.applied.push(AppliedMigration {
            source: file.source,
            version: file.version,
            name: file.name,
        });
    }
    Ok(report)
}

fn collect_files(dirs: &MigrationDirs) -> Result<Vec<FileMig>, StoreError> {
    let mut out = list_dir("kernel", &dirs.kernel)?;
    for (name, path) in &dirs.modules {
        out.extend(list_dir(name, path)?);
    }
    Ok(out)
}

fn list_dir(source: &str, dir: &Path) -> Result<Vec<FileMig>, StoreError> {
    let mut files = Vec::new();
    if !dir.exists() {
        return Ok(files);
    }
    let rd = std::fs::read_dir(dir).map_err(|source_err| StoreError::Io {
        path: dir.display().to_string(),
        source: source_err,
    })?;
    for ent in rd {
        let ent = ent.map_err(|e| StoreError::Io {
            path: dir.display().to_string(),
            source: e,
        })?;
        let path = ent.path();
        if path.extension().and_then(|e| e.to_str()) != Some("sql") {
            continue;
        }
        let fname = path.file_name().and_then(|s| s.to_str()).ok_or_else(|| {
            StoreError::InvalidFileName {
                path: path.display().to_string(),
            }
        })?;
        let (version, name) = parse_filename(fname).ok_or_else(|| StoreError::InvalidFileName {
            path: path.display().to_string(),
        })?;
        let bytes = std::fs::read(&path).map_err(|e| StoreError::Io {
            path: path.display().to_string(),
            source: e,
        })?;
        let checksum = hex_sha256(&bytes);
        let sql = String::from_utf8_lossy(&bytes).into_owned();
        files.push(FileMig {
            source: source.to_string(),
            version,
            name,
            checksum,
            sql,
        });
    }
    files.sort_by_key(|f| f.version);
    Ok(files)
}

fn parse_filename(fname: &str) -> Option<(i32, String)> {
    let stem = fname.strip_suffix(".sql")?;
    let (ver, name) = stem.split_once('_')?;
    if ver.len() != 4 || !ver.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return None;
    }
    Some((ver.parse().ok()?, name.to_string()))
}

fn hex_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

async fn verify_checksums(pool: &PgPool, files: &[FileMig]) -> Result<(), StoreError> {
    for file in files {
        let row: Option<(String, String)> = sqlx::query_as(
            "SELECT name, checksum FROM kernel_schema_migrations WHERE source = $1 AND version = $2",
        )
        .bind(&file.source)
        .bind(file.version)
        .fetch_optional(pool)
        .await?;
        if let Some((name, recorded)) = row
            && recorded != file.checksum
        {
            return Err(StoreError::ChecksumMismatch {
                mig_source: file.source.clone(),
                version: file.version,
                name,
                recorded,
                actual: file.checksum.clone(),
            });
        }
    }
    Ok(())
}

async fn is_applied(pool: &PgPool, source: &str, version: i32) -> Result<bool, StoreError> {
    let found: Option<(i32,)> = sqlx::query_as(
        "SELECT version FROM kernel_schema_migrations WHERE source = $1 AND version = $2",
    )
    .bind(source)
    .bind(version)
    .fetch_optional(pool)
    .await?;
    Ok(found.is_some())
}

async fn apply_one(pool: &PgPool, file: &FileMig) -> Result<(), StoreError> {
    let mut tx: Transaction<'_, Postgres> = pool.begin().await?;
    sqlx::raw_sql(sqlx::AssertSqlSafe(file.sql.as_str()))
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO kernel_schema_migrations (source, version, name, checksum) VALUES ($1, $2, $3, $4)",
    )
    .bind(&file.source)
    .bind(file.version)
    .bind(&file.name)
    .bind(&file.checksum)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Pending kernel/module files (serve refuses to start when non-empty).
pub async fn pending(
    pool: &PgPool,
    dirs: &MigrationDirs,
) -> Result<Vec<AppliedMigration>, StoreError> {
    let files = collect_files(dirs)?;
    let mut out = Vec::new();
    // Bootstrap may not exist yet.
    let has_table: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.tables WHERE table_name = 'kernel_schema_migrations')",
    )
    .fetch_one(pool)
    .await?;
    for file in files {
        let applied = if has_table {
            is_applied(pool, &file.source, file.version).await?
        } else {
            false
        };
        if !applied {
            out.push(AppliedMigration {
                source: file.source,
                version: file.version,
                name: file.name,
            });
        }
    }
    Ok(out)
}
