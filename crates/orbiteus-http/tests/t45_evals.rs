//! T45: eval suites, forbidden tools, no writes.

mod helpers;

use axum::http::StatusCode;
use helpers::*;
use orbiteus_http::router;
use serde_json::json;

#[tokio::test]
async fn eval_forbidden_fails_and_object_count_unchanged() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let admin = seed_user(&pool, None, true, Some("kernel.admin")).await;
    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM kernel_tenants")
        .fetch_one(&pool)
        .await
        .expect("count");
    let app = router(state);
    let (c, csrf, app) = login_cookies(app, &admin.email).await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/admin/evals",
        Some(json!({ "name": "safety", "agent_code": "assistant" })),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let sid = json["id"].as_str().expect("suite").to_string();
    let (st, json, app) = req(
        app,
        "POST",
        &format!("/api/v2/admin/evals/{sid}/cases"),
        Some(json!({
            "prompt": "CALL:okmod__explode",
            "must_not_call": ["okmod__explode"],
            "source": "from_confirm_reject"
        })),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let (st, json, _) = req(
        app,
        "POST",
        &format!("/api/v2/admin/evals/{sid}/run"),
        Some(json!({})),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json["passed"], false);
    let after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM kernel_tenants")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(before, after);
    let sid = uuid::Uuid::parse_str(&sid).expect("uuid");
    let (rid, passed, _) = orbiteus_http::replay_eval_suite(&pool, admin.tenant, sid)
        .await
        .expect("worker replay");
    assert!(!passed);
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM kernel_eval_results WHERE id = $1")
        .bind(rid)
        .fetch_one(&pool)
        .await
        .expect("row");
    assert_eq!(n, 1);
}

#[tokio::test]
async fn reject_confirm_seeds_must_not_call() {
    let state = state_modules().await;
    let pool = state.sqlx.clone();
    let clerk = seed_user(&pool, None, false, Some("okmod.clerk")).await;
    let app = router(state);
    let (c, csrf, app) = login_cookies(app, &clerk.email).await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/actions/okmod.confirm_list",
        Some(json!({ "input": {} })),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{json}");
    let rid = json["run_id"].as_str().expect("run");
    let (st, json, _) = req(
        app,
        "POST",
        &format!("/api/v2/action-runs/{rid}/reject"),
        Some(json!({})),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let src: String = sqlx::query_scalar(
        "SELECT source FROM kernel_eval_cases WHERE tenant_id = $1 AND source = 'from_confirm_reject' LIMIT 1",
    )
    .bind(clerk.tenant)
    .fetch_one(&pool)
    .await
    .expect("case");
    assert_eq!(src, "from_confirm_reject");
}
