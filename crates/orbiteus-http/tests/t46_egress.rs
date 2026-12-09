//! T46: cloud restricted_egress vs local.

mod helpers;

use axum::Json;
use axum::Router;
use axum::http::StatusCode;
use axum::routing::post;
use helpers::*;
use orbiteus_core::new_id;
use orbiteus_http::router;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

async fn spawn_capture(first_tool: &str, args: &str) -> (String, Arc<Mutex<Vec<String>>>) {
    let captured = Arc::new(Mutex::new(Vec::<String>::new()));
    let cap2 = captured.clone();
    let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let n2 = n.clone();
    let tool = first_tool.to_string();
    let arguments = args.to_string();
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let cap = cap2.clone();
            let n = n2.clone();
            let tool = tool.clone();
            let arguments = arguments.clone();
            async move {
                cap.lock().expect("lock").push(body.to_string());
                let i = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i == 0 {
                    Json(json!({
                        "choices": [{
                            "message": {
                                "role": "assistant",
                                "tool_calls": [{
                                    "id": "c1",
                                    "type": "function",
                                    "function": { "name": tool, "arguments": arguments }
                                }]
                            }
                        }],
                        "usage": { "prompt_tokens": 4, "completion_tokens": 2 }
                    }))
                } else {
                    Json(json!({
                        "choices": [{
                            "message": { "role": "assistant", "content": "done" }
                        }],
                        "usage": { "prompt_tokens": 5, "completion_tokens": 2 }
                    }))
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.ok();
    });
    (format!("http://{addr}"), captured)
}

#[tokio::test]
async fn cloud_blocks_restricted_object_payload() {
    let (base, captured) =
        spawn_capture("orbiteus__search_objects", r#"{"object":"okmod.item"}"#).await;
    let state = state_modules().await;
    let pool = state.sqlx.clone();
    let admin = seed_user(&pool, None, true, Some("kernel.admin")).await;
    sqlx::query(
        "INSERT INTO m_okmod_item (id, tenant_id, number, notes) VALUES ($1,$2,'IT-1','LAB-SECRET-NOTES')",
    )
    .bind(new_id())
    .bind(admin.tenant)
    .execute(&pool)
    .await
    .ok();
    let app = router(state);
    let (c, csrf, app) = login_cookies(app, &admin.email).await;
    let (_, _, app) = req(app, "GET", "/api/v2/agents", None, &c, None).await;
    let (st, cred, app) = req(
        app,
        "POST",
        "/api/v2/admin/ai/credentials",
        Some(json!({
            "provider": "openai_compatible",
            "label": "lab",
            "default_model": "x",
            "api_key": "sk-test",
            "base_url": base,
            "egress_class": "cloud"
        })),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{cred}");
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents/assistant/runs",
        Some(json!({ "prompt": "search items" })),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let rid = json["id"].as_str().expect("id");
    let (run, _) = wait_run(app, &c, rid).await;
    assert_eq!(run["status"], "succeeded", "{run}");
    let blob = captured.lock().expect("lock").join("\n");
    assert!(
        !blob.contains("LAB-SECRET-NOTES"),
        "restricted payload leaked to lab: {blob}"
    );
}

#[tokio::test]
async fn local_egress_receives_non_sensitive_fields() {
    let (base, captured) =
        spawn_capture("orbiteus__search_objects", r#"{"object":"okmod.item"}"#).await;
    let state = state_modules().await;
    let pool = state.sqlx.clone();
    let admin = seed_user(&pool, None, true, Some("kernel.admin")).await;
    sqlx::query(
        "INSERT INTO m_okmod_item (id, tenant_id, number, notes) VALUES ($1,$2,'IT-1','LAB-SECRET-NOTES')",
    )
    .bind(new_id())
    .bind(admin.tenant)
    .execute(&pool)
    .await
    .ok();
    let app = router(state);
    let (c, csrf, app) = login_cookies(app, &admin.email).await;
    let (_, _, app) = req(app, "GET", "/api/v2/agents", None, &c, None).await;
    let (st, cred, app) = req(
        app,
        "POST",
        "/api/v2/admin/ai/credentials",
        Some(json!({
            "provider": "openai_compatible",
            "label": "local",
            "default_model": "x",
            "api_key": "none",
            "base_url": base,
            "egress_class": "local"
        })),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{cred}");
    let (st, json, app) = req(
        app,
        "POST",
        "/api/v2/agents/assistant/runs",
        Some(json!({ "prompt": "search items" })),
        &c,
        Some(&csrf),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{json}");
    let rid = json["id"].as_str().expect("id");
    let (run, _) = wait_run(app, &c, rid).await;
    assert_eq!(run["status"], "succeeded", "{run}");
    let blob = captured.lock().expect("lock").join("\n");
    assert!(
        blob.contains("IT-1") || blob.contains("number"),
        "local egress should see non-sensitive fields: {blob}"
    );
    assert!(
        !blob.contains("LAB-SECRET-NOTES"),
        "sensitive notes should be redacted: {blob}"
    );
}
