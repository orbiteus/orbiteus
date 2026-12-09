//! T47: intelligence export redaction + tenant isolation.

mod helpers;

use axum::http::StatusCode;
use helpers::*;
use orbiteus_core::new_id;
use orbiteus_http::router;
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn export_redacts_secrets_and_cross_tenant_404() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let a = seed_user(&pool, None, true, Some("kernel.admin")).await;
    let b = seed_user(&pool, None, true, Some("kernel.admin")).await;
    sqlx::query(
        r#"
        INSERT INTO kernel_agents (id, tenant_id, code, name, instructions, is_system)
        VALUES ($1,$2,'assistant','Assistant','x',true)
        ON CONFLICT (tenant_id, code) DO NOTHING
        "#,
    )
    .bind(new_id())
    .bind(a.tenant)
    .execute(&pool)
    .await
    .ok();
    let agent: Uuid = sqlx::query_scalar(
        "SELECT id FROM kernel_agents WHERE tenant_id = $1 AND code = 'assistant'",
    )
    .bind(a.tenant)
    .fetch_one(&pool)
    .await
    .unwrap_or(new_id());
    sqlx::query(
        r#"
        INSERT INTO kernel_agent_runs
          (id, tenant_id, agent_id, user_id, trigger, status, prompt, output)
        VALUES ($1,$2,$3,$4,'chat','succeeded','use orb_pat_abc sk-secret','ok')
        "#,
    )
    .bind(new_id())
    .bind(a.tenant)
    .bind(agent)
    .bind(a.user)
    .execute(&pool)
    .await
    .expect("run");
    let app = router(state);
    let (ca, csrf_a, app) = login_cookies(app, &a.email).await;
    let (st, text, app) = req_text(
        app,
        "POST",
        "/api/v2/admin/intelligence/export",
        Some(json!({})),
        &ca,
        Some(&csrf_a),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{text}");
    assert!(!text.contains("orb_pat_"), "{text}");
    assert!(!text.contains("sk-"), "{text}");
    assert!(text.contains("***"), "{text}");

    let (cb, csrf_b, app) = login_cookies(app, &b.email).await;
    let (st, json, _) = req(
        app,
        "POST",
        "/api/v2/admin/intelligence/export",
        Some(json!({ "tenant_id": a.tenant })),
        &cb,
        Some(&csrf_b),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{json}");
}
