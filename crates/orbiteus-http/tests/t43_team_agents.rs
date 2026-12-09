//! T43: team share.

mod helpers;

use axum::http::StatusCode;
use helpers::*;
use orbiteus_http::router;
use serde_json::json;

#[tokio::test]
async fn team_shared_roles_gate() {
    let state = state_with().await;
    let pool = state.sqlx.clone();
    let admin = seed_user(&pool, None, true, Some("kernel.admin")).await;
    let ops = seed_user(&pool, Some(admin.tenant), false, Some("kernel.agent.share")).await;
    let other = seed_user(&pool, Some(admin.tenant), false, None).await;
    let app = router(state);
    let (cadmin, csrf, app) = login_cookies(app, &admin.email).await;
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/admin/agents",
        Some(json!({
            "code": "desk",
            "name": "Desk",
            "visibility": "team",
            "shared_roles": ["kernel.agent.share"]
        })),
        &cadmin,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    assert_eq!(json["visibility"], "team");

    let (cops, _, app) = login_cookies(app, &ops.email).await;
    let (st, json, app) = req(app, "GET", "/api/v2/agents/desk", None, &cops, None).await;
    assert_eq!(st, StatusCode::OK, "{json}");

    let (csales, _, app) = login_cookies(app, &other.email).await;
    let (st, _, _) = req(app, "GET", "/api/v2/agents/desk", None, &csales, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}
