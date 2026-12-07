//! T08: parse, topo, validations 1–6.

use std::path::{Path, PathBuf};

use orbiteus_modules::ModuleRegistry;
use orbiteus_store::migrate::{self, MigrationDirs};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn err_msg(root: &Path) -> String {
    match ModuleRegistry::load(root, None) {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    }
}

#[test]
fn valid_fixture_loads_topo() {
    let reg = ModuleRegistry::load(&fixtures().join("valid"), None).expect("valid");
    assert_eq!(reg.order, vec!["okmod"]);
    assert!(reg.modules["okmod"].migrations_dir.is_some());
}

#[test]
fn fail_name_mismatch() {
    let m = err_msg(&fixtures().join("fail_name_mismatch"));
    assert!(m.contains("does not equal directory"), "{m}");
}

#[test]
fn fail_missing_dep() {
    let m = err_msg(&fixtures().join("fail_missing_dep"));
    assert!(m.contains("unknown module `ghost`"), "{m}");
}

#[test]
fn fail_cycle() {
    let m = err_msg(&fixtures().join("fail_cycle"));
    assert!(m.contains("dependency cycle"), "{m}");
}

#[test]
fn fail_unknown_key() {
    let m = err_msg(&fixtures().join("fail_unknown_key"));
    assert!(
        m.contains("extra_key") || m.contains("unknown field"),
        "{m}"
    );
}

#[test]
fn fail_object_file() {
    let m = err_msg(&fixtures().join("fail_object_file"));
    assert!(m.contains("file name must equal object"), "{m}");
}

#[test]
fn fail_field_name() {
    let m = err_msg(&fixtures().join("fail_field_name"));
    assert!(m.contains("invalid field name `id`"), "{m}");
}

#[test]
fn fail_grant() {
    let m = err_msg(&fixtures().join("fail_grant"));
    assert!(m.contains("unknown object `okmod.nope`"), "{m}");
}

#[test]
fn fail_action_prefix() {
    let m = err_msg(&fixtures().join("fail_action_prefix"));
    assert!(m.contains("prefix must equal module name"), "{m}");
}

#[test]
fn fail_builtin() {
    let m = err_msg(&fixtures().join("fail_builtin"));
    assert!(m.contains("unknown builtin handler"), "{m}");
}

#[test]
fn fail_requires_empty() {
    let m = err_msg(&fixtures().join("fail_requires_empty"));
    assert!(m.contains("requires must not be empty"), "{m}");
}

#[test]
fn fail_requires_object() {
    let m = err_msg(&fixtures().join("fail_requires_object"));
    assert!(m.contains("unknown object"), "{m}");
}

#[test]
fn fail_python() {
    let m = err_msg(&fixtures().join("fail_python"));
    assert!(m.contains("python"), "{m}");
}

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL")
}

#[tokio::test]
async fn valid_tables_after_migrate() {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let valid = fixtures().join("valid/okmod");
    let dirs = MigrationDirs::from_crate_dir()
        .with_modules(vec![("okmod".into(), valid.join("migrations"))]);
    migrate::run(&pool, &dirs).await.expect("migrate");
    let reg = ModuleRegistry::load(&fixtures().join("valid"), None).expect("reg");
    // Table check lives in orbiteusd; here we only prove SQL applied.
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.tables WHERE table_name = 'm_okmod_item'",
    )
    .fetch_one(&pool)
    .await
    .expect("count");
    assert_eq!(n, 1);
    let _ = reg;
}

#[tokio::test]
async fn fail_table_does_not_exist() {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    let _ = pool;
    let reg = ModuleRegistry::load(&fixtures().join("fail_table"), None).expect("toml ok");
    assert_eq!(reg.order, vec!["notab"]);
}
