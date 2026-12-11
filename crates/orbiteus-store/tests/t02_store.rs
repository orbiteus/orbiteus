//! T02 acceptance: migrate, checksum, lock, audit rollback, outbox, idempotency.

use std::fs;
use std::path::PathBuf;

use orbiteus_core::{Actor, AuthMethod, Principal, new_id};
use orbiteus_store::audit::{AuditEntry, Outcome, record, record_standalone};
use orbiteus_store::idempotency;
use orbiteus_store::migrate::{self, MigrationDirs};
use orbiteus_store::{StoreError, connect_sea, enqueue};
use serde_json::json;
use sqlx::PgPool;

fn kernel_src() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations")
}

fn copy_kernel_to_temp() -> PathBuf {
    let dst = std::env::temp_dir().join(format!("orbiteus-t02-{}", new_id()));
    fs::create_dir_all(&dst).expect("tmpdir");
    for ent in fs::read_dir(kernel_src()).expect("migrations") {
        let ent = ent.expect("ent");
        let to = dst.join(ent.file_name());
        fs::copy(ent.path(), to).expect("copy");
    }
    dst
}

fn principal() -> Principal {
    Principal {
        user_id: new_id(),
        tenant_id: new_id(),
        actor: Actor::User,
        auth: AuthMethod::Cookie,
        is_superadmin: false,
        request_id: new_id().to_string(),
    }
}

#[sqlx::test(migrations = false)]
async fn fresh_db_migrates(pool: PgPool) {
    let dirs = MigrationDirs::kernel_only(kernel_src());
    let report = migrate::run(&pool, &dirs).await.expect("migrate");
    let n = kernel_sql_count();
    assert_eq!(report.applied.len(), n);
    assert_eq!(report.applied[0].source, "kernel");
    assert_eq!(report.applied[0].version, 1);
    assert_eq!(report.applied[0].name, "kernel");
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.tables WHERE table_name = 'kernel_tenants')",
    )
    .fetch_one(&pool)
    .await
    .expect("exists");
    assert!(exists);
}

#[sqlx::test(migrations = false)]
async fn second_run_is_noop(pool: PgPool) {
    let dirs = MigrationDirs::kernel_only(kernel_src());
    migrate::run(&pool, &dirs).await.expect("first");
    let (applied_at,): (time::OffsetDateTime,) = sqlx::query_as(
        "SELECT applied_at FROM kernel_schema_migrations WHERE source = 'kernel' AND version = 1",
    )
    .fetch_one(&pool)
    .await
    .expect("row");
    let report = migrate::run(&pool, &dirs).await.expect("second");
    assert!(report.applied.is_empty());
    let (again,): (time::OffsetDateTime,) = sqlx::query_as(
        "SELECT applied_at FROM kernel_schema_migrations WHERE source = 'kernel' AND version = 1",
    )
    .fetch_one(&pool)
    .await
    .expect("row");
    assert_eq!(applied_at, again);
}

#[sqlx::test(migrations = false)]
async fn edited_applied_file_checksum_error(pool: PgPool) {
    let dir = copy_kernel_to_temp();
    let dirs = MigrationDirs::kernel_only(&dir);
    migrate::run(&pool, &dirs).await.expect("first");
    let path = dir.join("0001_kernel.sql");
    let mut sql = fs::read_to_string(&path).expect("read");
    sql.push_str("\n-- tampered\n");
    fs::write(&path, sql).expect("write");
    let err = migrate::run(&pool, &dirs).await.expect_err("checksum");
    assert!(
        matches!(err, StoreError::ChecksumMismatch { version: 1, .. }),
        "{err}"
    );
}

#[sqlx::test(migrations = false)]
async fn concurrent_runners_one_applies(pool: PgPool) {
    let dirs = MigrationDirs::kernel_only(kernel_src());
    let a = pool.clone();
    let b = pool.clone();
    let dirs_a = dirs.clone();
    let dirs_b = dirs.clone();
    let (r1, r2) = tokio::join!(migrate::run(&a, &dirs_a), migrate::run(&b, &dirs_b));
    let r1 = r1.expect("r1");
    let r2 = r2.expect("r2");
    let files = kernel_sql_count();
    assert_eq!(
        r1.applied.len() + r2.applied.len(),
        files,
        "exactly one runner applies all files"
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_schema_migrations")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(n, files as i64);
}

fn kernel_sql_count() -> usize {
    fs::read_dir(kernel_src())
        .expect("migrations")
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("sql"))
        .count()
}

#[sqlx::test(migrations = false)]
async fn audit_row_rolls_back_with_tx(pool: PgPool) {
    migrate::run(&pool, &MigrationDirs::kernel_only(kernel_src()))
        .await
        .expect("migrate");
    let p = principal();
    let mut tx = pool.begin().await.expect("begin");
    record(
        &mut tx,
        AuditEntry {
            principal: &p,
            object: Some("kernel.user"),
            record_id: Some(p.user_id),
            operation: "create",
            action_id: None,
            outcome: Outcome::Ok,
            diff: Some(json!({"name": [null, "Ada"]})),
            metadata: json!({"password": "hunter2"}),
        },
    )
    .await
    .expect("record");
    tx.rollback().await.expect("rollback");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_audit_log")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(n, 0);

    record_standalone(
        &pool,
        AuditEntry {
            principal: &p,
            object: None,
            record_id: None,
            operation: "auth.login_failed",
            action_id: None,
            outcome: Outcome::Denied,
            diff: None,
            metadata: json!({}),
        },
    )
    .await
    .expect("standalone");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM kernel_audit_log")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(n, 1);
    let (meta,): (serde_json::Value,) =
        sqlx::query_as("SELECT metadata FROM kernel_audit_log LIMIT 1")
            .fetch_one(&pool)
            .await
            .expect("meta");
    assert_eq!(meta, json!({}));
}

#[sqlx::test(migrations = false)]
async fn audit_sanitizes_password_keys(pool: PgPool) {
    migrate::run(&pool, &MigrationDirs::kernel_only(kernel_src()))
        .await
        .expect("migrate");
    let p = principal();
    record_standalone(
        &pool,
        AuditEntry {
            principal: &p,
            object: None,
            record_id: None,
            operation: "admin.user_created",
            action_id: None,
            outcome: Outcome::Ok,
            diff: Some(json!({"password": ["x", "y"]})),
            metadata: json!({"token": "abc"}),
        },
    )
    .await
    .expect("standalone");
    let (diff, meta): (serde_json::Value, serde_json::Value) =
        sqlx::query_as("SELECT diff, metadata FROM kernel_audit_log LIMIT 1")
            .fetch_one(&pool)
            .await
            .expect("row");
    assert_eq!(diff["password"], "***");
    assert_eq!(meta["token"], "***");
}

#[sqlx::test(migrations = false)]
async fn outbox_enqueue_and_idempotency(pool: PgPool) {
    migrate::run(&pool, &MigrationDirs::kernel_only(kernel_src()))
        .await
        .expect("migrate");
    let tenant = new_id();
    let user = new_id();
    let mut tx = pool.begin().await.expect("begin");
    let oid = enqueue(&mut tx, tenant, "mail.send", json!({"to": ["a@b.c"]}), None)
        .await
        .expect("enqueue");
    idempotency::insert_started(&mut tx, tenant, user, "k1", "hash-a")
        .await
        .expect("start");
    idempotency::store_response(&mut tx, tenant, user, "k1", 200, json!({"ok": true}))
        .await
        .expect("store");
    tx.commit().await.expect("commit");

    let status: String = sqlx::query_scalar("SELECT status FROM kernel_outbox WHERE id = $1")
        .bind(oid)
        .fetch_one(&pool)
        .await
        .expect("status");
    assert_eq!(status, "pending");

    let mut tx = pool.begin().await.expect("begin2");
    let row = idempotency::fetch(&mut tx, tenant, user, "k1")
        .await
        .expect("fetch")
        .expect("row");
    assert_eq!(row.request_hash, "hash-a");
    assert_eq!(row.response_status, Some(200));
}

#[tokio::test]
async fn seaorm_and_sqlx_connect_to_compose() {
    let url = std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL or ORB_DATABASE_URL");
    let sqlx_pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    sqlx::query("SELECT 1")
        .execute(&sqlx_pool)
        .await
        .expect("sqlx ping");
    let sea = connect_sea(&url, 5).await.expect("sea-orm");
    use sea_orm::ConnectionTrait;
    sea.execute_unprepared("SELECT 1").await.expect("sea ping");
}
