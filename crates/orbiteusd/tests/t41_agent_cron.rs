//! T41: scheduled agents enqueue `agent.run` as `run_as_user_id`.

use orbiteus_core::new_id;
use orbiteus_http::connect_redis;
use orbiteus_store::migrate::{self, MigrationDirs};
use orbiteusd::schedules::tick_agents;
use sqlx::Row;
use time::{Duration, OffsetDateTime};

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .or_else(|_| std::env::var("ORB_DATABASE_URL"))
        .expect("DATABASE_URL")
}
fn redis_url() -> String {
    std::env::var("ORB_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6380/0".into())
}

#[tokio::test]
async fn due_cron_enqueues_agent_run() {
    let url = database_url();
    let pool = orbiteus_store::connect_sqlx(&url, 5).await.expect("sqlx");
    migrate::run(&pool, &MigrationDirs::from_crate_dir())
        .await
        .expect("migrate");
    let tenant = new_id();
    sqlx::query("INSERT INTO kernel_tenants (id, slug, name) VALUES ($1,$2,$3)")
        .bind(tenant)
        .bind(format!("t{}", tenant.as_simple()))
        .bind("Acme")
        .execute(&pool)
        .await
        .expect("tenant");
    let uid = new_id();
    sqlx::query(
        "INSERT INTO kernel_users (id, tenant_id, email, name, password_hash) VALUES ($1,$2,$3,'Ada','x')",
    )
    .bind(uid)
    .bind(tenant)
    .bind(format!("ada-cron-{}@acme.test", uid))
    .execute(&pool)
    .await
    .expect("user");
    let aid = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_agents (id, tenant_id, code, name, instructions, schedule_cron, schedule_prompt, run_as_user_id, active)
        VALUES ($1,$2,'watch','Watch','x','* * * * *','check inbound', $3, true)
        "#,
    )
    .bind(aid)
    .bind(tenant)
    .bind(uid)
    .execute(&pool)
    .await
    .expect("agent");
    let mut redis = connect_redis(&redis_url()).await.expect("redis");
    let now = OffsetDateTime::now_utc();
    tick_agents(&pool, &mut redis, tenant, now + Duration::minutes(1))
        .await
        .expect("tick");
    let row = sqlx::query(
        "SELECT trigger, user_id, prompt, status FROM kernel_agent_runs WHERE tenant_id = $1 AND agent_id = $2",
    )
    .bind(tenant)
    .bind(aid)
    .fetch_one(&pool)
    .await
    .expect("run");
    let trigger: String = row.get("trigger");
    let user_id: uuid::Uuid = row.get("user_id");
    let prompt: String = row.get("prompt");
    assert_eq!(trigger, "schedule");
    assert_eq!(user_id, uid);
    assert_eq!(prompt, "check inbound");
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_outbox WHERE tenant_id = $1 AND kind = 'agent.run'",
    )
    .bind(tenant)
    .fetch_one(&pool)
    .await
    .expect("outbox");
    assert!(n >= 1);
}
