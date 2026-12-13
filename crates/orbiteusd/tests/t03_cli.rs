//! T03 CLI: init --force, tenant slug, pending migrate gate, bootstrap.

use std::process::{Command, Stdio};

use orbiteus_core::Config;
use orbiteus_store::migrate::{self, MigrationDirs};
use orbiteusd::init;
use orbiteusd::serve::refuse_if_pending;
use orbiteusd::tenants;
use sqlx::PgPool;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_orbiteusd")
}

#[test]
fn init_writes_app_toml_second_run_needs_force() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("app.toml");
    let out = Command::new(bin())
        .args([
            "init",
            "--name",
            "Acme Ops",
            "--path",
            path.to_str().expect("utf8"),
        ])
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let body = std::fs::read_to_string(&path).expect("read");
    assert!(body.contains("name = \"Acme Ops\""));
    assert!(body.contains("slug = \"acme-ops\""));

    let out = Command::new(bin())
        .args([
            "init",
            "--name",
            "Acme Ops",
            "--path",
            path.to_str().expect("utf8"),
        ])
        .output()
        .expect("run");
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("--force") || String::from_utf8_lossy(&out.stdout).contains("--force"));

    let out = Command::new(bin())
        .args([
            "init",
            "--name",
            "Acme Ops",
            "--force",
            "--path",
            path.to_str().expect("utf8"),
        ])
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn init_invalid_slug_rejected() {
    let dir = tempfile::tempdir().expect("tmp");
    let path = dir.path().join("app.toml");
    let err = init::run(&path, "Acme", Some("NOPE"), false).unwrap_err();
    assert!(err.to_string().contains("invalid tenant slug"));
}

#[test]
fn refuse_serve_when_pending() {
    refuse_if_pending(0).expect("none");
    let err = refuse_if_pending(1).unwrap_err();
    assert!(err.to_string().contains("pending migration"));
}

#[sqlx::test(migrations = false)]
async fn create_tenant_rejects_invalid_and_duplicate(pool: PgPool) {
    migrate::run(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    tenants::create_on(&pool, "Nope", "x")
        .await
        .expect_err("invalid");
    tenants::create_on(&pool, "acme", "Acme")
        .await
        .expect("create");
    let err = tenants::create_on(&pool, "acme", "Acme 2")
        .await
        .expect_err("dup");
    assert!(err.to_string().contains("already exists"));
}

#[sqlx::test(migrations = false)]
async fn pending_then_refuse(pool: PgPool) {
    let pending = migrate::pending(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("pending");
    assert!(!pending.is_empty());
    refuse_if_pending(pending.len()).expect_err("refuse");
    migrate::run(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let pending = migrate::pending(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("pending");
    refuse_if_pending(pending.len()).expect("clean");
}

#[sqlx::test(migrations = false)]
async fn bootstrap_creates_admin_once(pool: PgPool) {
    migrate::run(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let vars = std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        (
            "ORB_DATABASE_URL".into(),
            std::env::var("DATABASE_URL")
                .or_else(|_| std::env::var("ORB_DATABASE_URL"))
                .unwrap_or_else(|_| {
                    "postgres://orbiteus:orbiteus@127.0.0.1:5433/orbiteus_test".into()
                }),
        ),
        ("ORB_REDIS_URL".into(), "redis://127.0.0.1:6380/0".into()),
        (
            "ORB_JWT_SECRET".into(),
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
        ),
        (
            "ORB_SECRETS_KEY".into(),
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
        ),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_BOOTSTRAP_EMAIL".into(), "admin@acme.test".into()),
        (
            "ORB_BOOTSTRAP_PASSWORD".into(),
            "change-me-in-dev-16".into(),
        ),
        ("ORB_BOOTSTRAP_TENANT_SLUG".into(), "acme".into()),
        ("ORB_ENV".into(), "test".into()),
    ]);
    let cfg = Config::from_map(vars).expect("cfg");
    orbiteusd::bootstrap::maybe_bootstrap(&cfg, &pool)
        .await
        .expect("boot");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_users")
        .fetch_one(&pool)
        .await
        .expect("n");
    assert_eq!(n, 1);
    orbiteusd::bootstrap::maybe_bootstrap(&cfg, &pool)
        .await
        .expect("second");
    let n2: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_users")
        .fetch_one(&pool)
        .await
        .expect("n2");
    assert_eq!(n2, 1);
}

#[sqlx::test(migrations = false)]
async fn bootstrap_concurrent_replicas_one_admin(pool: PgPool) {
    migrate::run(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let vars = std::collections::HashMap::from([
        ("ORB_PUBLIC_URL".into(), "http://localhost:8080".into()),
        (
            "ORB_DATABASE_URL".into(),
            std::env::var("DATABASE_URL")
                .or_else(|_| std::env::var("ORB_DATABASE_URL"))
                .unwrap_or_else(|_| {
                    "postgres://orbiteus:orbiteus@127.0.0.1:5433/orbiteus_test".into()
                }),
        ),
        ("ORB_REDIS_URL".into(), "redis://127.0.0.1:6380/0".into()),
        (
            "ORB_JWT_SECRET".into(),
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into(),
        ),
        (
            "ORB_SECRETS_KEY".into(),
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
        ),
        ("ORB_APP_NAME".into(), "Acme Ops".into()),
        ("ORB_BOOTSTRAP_EMAIL".into(), "admin@acme.test".into()),
        (
            "ORB_BOOTSTRAP_PASSWORD".into(),
            "change-me-in-dev-16".into(),
        ),
        ("ORB_BOOTSTRAP_TENANT_SLUG".into(), "acme".into()),
        ("ORB_ENV".into(), "test".into()),
    ]);
    let cfg = Config::from_map(vars).expect("cfg");
    let a = orbiteusd::bootstrap::maybe_bootstrap(&cfg, &pool);
    let b = orbiteusd::bootstrap::maybe_bootstrap(&cfg, &pool);
    let (ra, rb) = tokio::join!(a, b);
    ra.expect("boot a");
    rb.expect("boot b");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_users")
        .fetch_one(&pool)
        .await
        .expect("n");
    assert_eq!(n, 1);
}

#[test]
fn prune_build_cache_reports_bytes() {
    let dir = tempfile::tempdir().expect("tmp");
    let target = dir.path().join("target");
    std::fs::create_dir_all(target.join("debug")).expect("debug");
    std::fs::write(
        target.join("CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n# created by cargo\n",
    )
    .expect("tag");
    std::fs::write(target.join("debug/stub"), [0u8; 32]).expect("stub");
    let out = Command::new(bin())
        .args([
            "prune-build-cache",
            "--target-dir",
            target.to_str().expect("utf8"),
        ])
        .env("ORB_BUILD_CACHE_MAX_GB", "3")
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("build-cache:"), "{stdout}");
}

#[test]
fn check_subcommand_ok() {
    let out = Command::new(bin())
        .arg("check")
        .env("ORB_BUILD_CACHE_MAX_GB", "0")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("check: ok"));
}
