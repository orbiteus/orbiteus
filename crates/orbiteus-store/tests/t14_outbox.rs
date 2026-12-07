//! T14: SKIP LOCKED, backoff, dead letter, crash reset, audit prune.

use orbiteus_core::{Actor, AuthMethod, Principal, new_id};
use orbiteus_store::audit::{AuditEntry, Outcome};
use orbiteus_store::migrate::{self, MigrationDirs};
use orbiteus_store::outbox::{
    claim, defer_unhandled, enqueue, finish_claimed, mark_failure, reset_stale_running,
};
use orbiteus_store::{prune_all, record_standalone};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn kernel() -> MigrationDirs {
    MigrationDirs::kernel_only(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations"),
    )
}

async fn tenant(pool: &PgPool) -> Uuid {
    let id = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(id)
        .bind(format!("t{}", &id.as_simple().to_string()[..8]))
        .bind("T")
        .execute(pool)
        .await
        .expect("tenant");
    id
}

#[sqlx::test(migrations = false)]
async fn skip_locked_two_tasks_split_one_row(pool: PgPool) {
    migrate::run(&pool, &kernel()).await.expect("migrate");
    let tenant = new_id();
    let mut tx = pool.begin().await.expect("tx");
    enqueue(&mut tx, tenant, "mail.send", json!({"to": ["a@b.c"]}), None)
        .await
        .expect("enq");
    tx.commit().await.expect("c");
    let (a, b) = tokio::join!(claim(&pool, 50), claim(&pool, 50));
    let n = a.expect("a").len() + b.expect("b").len();
    assert_eq!(n, 1);
}

#[sqlx::test(migrations = false)]
async fn backoff_then_dead_at_twelve(pool: PgPool) {
    migrate::run(&pool, &kernel()).await.expect("migrate");
    let tenant = new_id();
    let mut tx = pool.begin().await.expect("tx");
    let id = enqueue(&mut tx, tenant, "mail.send", json!({}), None)
        .await
        .expect("enq");
    tx.commit().await.expect("c");
    let rows = claim(&pool, 1).await.expect("claim");
    assert_eq!(rows.len(), 1);
    let st = mark_failure(&pool, id, "boom").await.expect("fail1");
    assert_eq!(st, "pending");
    let ok: bool = sqlx::query_scalar(
        r#"
        SELECT next_attempt_at > now() + interval '8 seconds'
           AND next_attempt_at < now() + interval '12 seconds'
        FROM kernel_outbox WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .expect("delay");
    assert!(ok, "backoff ~10s");
    sqlx::query("UPDATE kernel_outbox SET next_attempt_at = now() WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .expect("due");
    for i in 2..=11 {
        let _ = claim(&pool, 1).await.expect("c");
        let st = mark_failure(&pool, id, "boom").await.expect("f");
        assert_eq!(st, "pending", "attempt {i}");
        sqlx::query("UPDATE kernel_outbox SET next_attempt_at = now() WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .expect("due");
    }
    let _ = claim(&pool, 1).await.expect("c12");
    let st = mark_failure(&pool, id, "boom").await.expect("dead");
    assert_eq!(st, "dead");
    let status: String = sqlx::query_scalar("SELECT status FROM kernel_outbox WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .expect("st");
    assert_eq!(status, "dead");
}

#[sqlx::test(migrations = false)]
async fn stale_running_reset(pool: PgPool) {
    migrate::run(&pool, &kernel()).await.expect("migrate");
    let tenant = new_id();
    let mut tx = pool.begin().await.expect("tx");
    let id = enqueue(&mut tx, tenant, "mail.send", json!({}), None)
        .await
        .expect("enq");
    tx.commit().await.expect("c");
    sqlx::query(
        "UPDATE kernel_outbox SET status = 'running', updated_at = now() - interval '6 minutes' WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .expect("stale");
    let n = reset_stale_running(&pool).await.expect("reset");
    assert_eq!(n, 1);
    let status: String = sqlx::query_scalar("SELECT status FROM kernel_outbox WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .expect("st");
    assert_eq!(status, "pending");
}

#[sqlx::test(migrations = false)]
async fn finish_completes_action_run(pool: PgPool) {
    migrate::run(&pool, &kernel()).await.expect("migrate");
    let tenant = tenant(&pool).await;
    let user = new_id();
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'A','x')",
    )
    .bind(user)
    .bind(tenant)
    .bind(format!("{user}@t.test"))
    .execute(&pool)
    .await
    .expect("user");
    let run = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_action_runs (id, tenant_id, action_id, user_id, actor, status, input, request_id)
        VALUES ($1,$2,'okmod.notify',$3,'user','queued','{}','r')
        "#,
    )
    .bind(run)
    .bind(tenant)
    .bind(user)
    .execute(&pool)
    .await
    .expect("run");
    let mut tx = pool.begin().await.expect("tx");
    enqueue(&mut tx, tenant, "mail.send", json!({}), Some(run))
        .await
        .expect("enq");
    tx.commit().await.expect("c");
    let rows = claim(&pool, 1).await.expect("claim");
    finish_claimed(&pool, &rows[0], Ok(())).await.expect("done");
    let (op, actor, uid): (String, String, Option<Uuid>) = sqlx::query_as(
        "SELECT operation, actor, user_id FROM kernel_audit_log WHERE operation = 'effect.mail_send'",
    )
    .fetch_one(&pool)
    .await
    .expect("effect audit");
    assert_eq!(op, "effect.mail_send");
    assert_eq!(actor, "system");
    assert!(uid.is_none(), "system actor must not store nil user_id");
    let st: String = sqlx::query_scalar("SELECT status FROM kernel_action_runs WHERE id = $1")
        .bind(run)
        .fetch_one(&pool)
        .await
        .expect("run st");
    assert_eq!(st, "succeeded");
}

#[sqlx::test(migrations = false)]
async fn prune_keeps_auth_under_365_and_honours_retention(pool: PgPool) {
    migrate::run(&pool, &kernel()).await.expect("migrate");
    let tenant = tenant(&pool).await;
    sqlx::query(
        "INSERT INTO kernel_settings (tenant_id, key, value) VALUES ($1, 'audit.retention_days', '30'::jsonb)",
    )
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("set");
    let p = Principal {
        user_id: new_id(),
        tenant_id: tenant,
        actor: Actor::User,
        auth: AuthMethod::Cookie,
        is_superadmin: false,
        request_id: "r".into(),
    };
    for (op, days) in [
        ("object.create", 40i64),
        ("auth.login", 40),
        ("auth.login", 400),
        ("admin.user_created", 40),
    ] {
        record_standalone(
            &pool,
            AuditEntry {
                principal: &p,
                object: None,
                record_id: None,
                operation: op,
                action_id: None,
                outcome: Outcome::Ok,
                diff: None,
                metadata: json!({}),
            },
        )
        .await
        .expect("audit");
        sqlx::query(
            r#"
            UPDATE kernel_audit_log SET created_at = now() - ($1::int * interval '1 day')
            WHERE id = (SELECT id FROM kernel_audit_log ORDER BY created_at DESC LIMIT 1)
            "#,
        )
        .bind(days)
        .execute(&pool)
        .await
        .expect("age");
    }
    let deleted = prune_all(&pool, Some(tenant)).await.expect("prune");
    assert_eq!(deleted, 2);
    let ops: Vec<String> = sqlx::query_scalar(
        "SELECT operation FROM kernel_audit_log WHERE tenant_id = $1 ORDER BY operation",
    )
    .bind(tenant)
    .fetch_all(&pool)
    .await
    .expect("left");
    assert_eq!(
        ops,
        vec!["admin.user_created".to_string(), "auth.login".into()]
    );
}

#[sqlx::test(migrations = false)]
async fn unhandled_kind_does_not_burn_attempts(pool: PgPool) {
    migrate::run(&pool, &kernel()).await.expect("migrate");
    let mut tx = pool.begin().await.expect("tx");
    let id = enqueue(&mut tx, new_id(), "knowledge.ingest", json!({}), None)
        .await
        .expect("enq");
    tx.commit().await.expect("c");
    let _ = claim(&pool, 1).await.expect("claim");
    defer_unhandled(&pool, id).await.expect("defer");
    let (status, attempts): (String, i32) =
        sqlx::query_as("SELECT status, attempts FROM kernel_outbox WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("row");
    assert_eq!(status, "pending");
    assert_eq!(attempts, 0);
}

#[sqlx::test(migrations = false)]
async fn prune_accepts_json_string_days(pool: PgPool) {
    migrate::run(&pool, &kernel()).await.expect("migrate");
    let tenant = tenant(&pool).await;
    sqlx::query(
        "INSERT INTO kernel_settings (tenant_id, key, value) VALUES ($1, 'audit.retention_days', '\"40\"'::jsonb)",
    )
    .bind(tenant)
    .execute(&pool)
    .await
    .expect("set");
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
    .expect("audit");
    sqlx::query("UPDATE kernel_audit_log SET created_at = now() - interval '50 days'")
        .execute(&pool)
        .await
        .expect("age");
    let n = prune_all(&pool, Some(tenant)).await.expect("prune");
    assert_eq!(n, 1);
}
