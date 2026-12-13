//! T08: `orbiteusd check` table rule.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use orbiteus_modules::ModuleRegistry;
use orbiteusd::modules_check;
use sqlx::PgPool;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates")
        .join("orbiteus-modules/tests/fixtures")
}

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL")
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_orbiteusd")
}

#[tokio::test]
async fn check_ok_empty_modules_without_db() {
    let dir = tempfile::tempdir().expect("tmp");
    let out = Command::new(bin())
        .env("ORB_MODULES_PATH", dir.path())
        .env("ORB_BUILD_CACHE_MAX_GB", "0")
        .env_remove("DATABASE_URL")
        .env_remove("ORB_DATABASE_URL")
        .arg("check")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("check: ok (0 modules)"),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[tokio::test]
async fn check_tables_valid_and_missing() {
    let url = database_url();
    let pool: PgPool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let valid_root = fixtures().join("valid");
    let dirs = orbiteus_store::migrate::MigrationDirs::from_crate_dir()
        .with_modules(vec![("okmod".into(), valid_root.join("okmod/migrations"))]);
    orbiteus_store::migrate::run(&pool, &dirs)
        .await
        .expect("migrate");
    let reg = ModuleRegistry::load(&valid_root, None).expect("reg");
    modules_check::check_tables(&pool, &reg)
        .await
        .expect("tables");

    let missing = ModuleRegistry::load(&fixtures().join("fail_table"), None).expect("toml");
    let err = modules_check::check_tables(&pool, &missing)
        .await
        .expect_err("missing table");
    let msg = err.to_string();
    assert!(msg.contains("m_notab_item"), "{msg}");
    assert!(msg.contains("does not exist"), "{msg}");
}

#[test]
fn check_lists_compiled_module_handlers() {
    let dir = tempfile::tempdir().expect("tmp");
    let out = Command::new(bin())
        .env("ORB_MODULES_PATH", dir.path())
        .env("ORB_BUILD_CACHE_MAX_GB", "0")
        .env_remove("DATABASE_URL")
        .env_remove("ORB_DATABASE_URL")
        .arg("check")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("module handlers:"), "{stdout}");
    assert!(stdout.contains("okmod.ping"), "{stdout}");
}

#[test]
fn compiled_handlers_match_valid_okmod() {
    let valid_root = fixtures().join("valid");
    let reg = ModuleRegistry::load(&valid_root, None).expect("reg");
    orbiteusd::modules_check::verify_compiled_handlers(
        &reg,
        &orbiteus_actions::HandlerRegistry::product(),
    )
    .expect("compiled");
}

#[test]
fn missing_compiled_handler_fails_check() {
    let valid_root = fixtures().join("valid");
    let reg = ModuleRegistry::load(&valid_root, None).expect("reg");
    let err = orbiteusd::modules_check::verify_compiled_handlers(
        &reg,
        &orbiteus_actions::HandlerRegistry::empty(),
    )
    .expect_err("missing");
    assert!(
        err.to_string().contains("not compiled into the kernel"),
        "{err}"
    );
}
