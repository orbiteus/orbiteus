//! T42: personal agents isolation.

mod helpers;

use axum::http::StatusCode;
use helpers::*;
use orbiteus_http::router;
use serde_json::json;

#[tokio::test]
async fn personal_create_isolation_and_no_impersonation() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let a = seed_user(&pool, None, false, None).await;
    let b = seed_user(&pool, Some(a.tenant), false, None).await;
    let app = router(state);
    let (ca, csrf_a, app) = login_cookies(app, &a.email).await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents",
        Some(json!({
            "code": "mine",
            "name": "Mine",
            "instructions": "do my job"
        })),
        &ca,
        Some(&csrf_a),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    assert_eq!(json["visibility"], "personal");
    assert_eq!(json["owner_user_id"], a.user.to_string());
    assert_eq!(json["run_as_user_id"], a.user.to_string());

    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents",
        Some(json!({
            "code": "imp",
            "name": "Imp",
            "run_as_user_id": b.user
        })),
        &ca,
        Some(&csrf_a),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{json}");

    let (cb, csrf_b, app) = login_cookies(app, &b.email).await;
    let (st, _, app) = req(app, "GET", "/api/v2/agents/mine", None, &cb, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, json, _) = req(
        app,
        "POST",
        "/api/v2/agents/mine/runs",
        Some(json!({ "prompt": "hi" })),
        &cb,
        Some(&csrf_b),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{json}");
}

#[tokio::test]
async fn personal_allowlist_cannot_exceed_owner_rbac() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let a = seed_user(&pool, None, false, None).await;
    let app = router(state);
    let (ca, csrf_a, app) = login_cookies(app, &a.email).await;
    let (st, json, _) = req(
        app,
        "POST",
        "/api/v2/agents",
        Some(json!({
            "code": "ops",
            "name": "Ops",
            "allowed_actions": ["okmod.explode"]
        })),
        &ca,
        Some(&csrf_a),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{json}");
}
