//! T14: `audit prune` CLI.

use std::process::Command;

use orbiteus_core::{Actor, AuthMethod, Principal, new_id};
use orbiteus_store::audit::{AuditEntry, Outcome, record_standalone};
use orbiteus_store::migrate::{self, MigrationDirs};
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn audit_prune_cli_deletes_expired(pool: PgPool) {
    migrate::run(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,'prune-me','P')")
        .bind(tenant)
        .execute(&pool)
        .await
        .expect("t");
    sqlx::query(
        "INSERT INTO kernel_settings (tenant_id, key, value) VALUES ($1,'audit.retention_days','30'::jsonb)",
    )
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("s");
    let p = Principal {
        user_id: new_id(),
        tenant_id: tenant,
        actor: Actor::User,
        auth: AuthMethod::Cookie,
        is_superadmin: false,
        request_id: "r".into(),
    };
    record_standalone(
        &pool,
        AuditEntry {
            principal: &p,
            object: None,
            record_id: None,
            operation: "object.create",
            action_id: None,
            outcome: Outcome::Ok,
            diff: None,
            metadata: json!({}),
        },
    )
    .await
    .expect("row");
    sqlx::query("UPDATE kernel_audit_log SET created_at = now() - interval '40 days'")
        .execute(&pool)
        .await
        .expect("age");
    let n = orbiteusd::worker::prune_on(&pool, Some(tenant))
        .await
        .expect("prune");
    assert_eq!(n, 1);
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM kernel_audit_log")
        .fetch_one(&pool)
        .await
        .expect("left");
    assert_eq!(left, 0);
}

#[test]
fn audit_prune_help_is_wired() {
    let out = Command::new(env!("CARGO_BIN_EXE_orbiteusd"))
        .args(["audit", "prune", "--help"])
        .output()
        .expect("run");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("--tenant"), "{stdout}");
}
