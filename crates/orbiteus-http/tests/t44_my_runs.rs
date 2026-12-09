//! T44: mine filter + eval-draft.

mod helpers;

use axum::http::StatusCode;
use helpers::*;
use orbiteus_http::router;
use serde_json::json;

#[tokio::test]
async fn mine_omits_other_personal_runs_and_eval_draft() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let a = seed_user(&pool, None, false, None).await;
    let b = seed_user(&pool, Some(a.tenant), false, None).await;
    let app = router(state);
    let (ca, csrf_a, app) = login_cookies(app, &a.email).await;
    let (_, _, app) = req(app, "GET", "/api/v2/agents", None, &ca, None).await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents/assistant/runs",
        Some(json!({ "prompt": "alpha" })),
        &ca,
        Some(&csrf_a),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let rid = json["id"].as_str().expect("id").to_string();

    let (cb, _, app) = login_cookies(app, &b.email).await;
    let (st, json, app) = req(app, "GET", "/api/v2/agent-runs?mine=true", None, &cb, None).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let items = json["items"].as_array().cloned().unwrap_or_default();
    assert!(
        items.iter().all(|i| i["id"] != rid),
        "other user's run leaked: {json}"
    );

    let (st, json, _) = req(
        app,
        "POST",
        &format!("/api/v2/agent-runs/{rid}/eval-draft"),
        Some(json!({})),
        &ca,
        Some(&csrf_a),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    assert!(json.get("suite_id").is_some());
}
