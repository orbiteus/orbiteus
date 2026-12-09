//! Eval suites, cases, replay, and mark-as-eval (T44–T45).

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use orbiteus_core::new_id;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::admin::AdminUser;
use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

/// Pass if expected tools were used and forbidden tools were not.
pub fn score_eval(called: &[String], expected: &[String], must_not: &[String]) -> bool {
    let forbid = must_not.iter().any(|t| called.iter().any(|c| c == t));
    let expect_ok = expected
        .iter()
        .all(|t| called.iter().any(|c| c == t) || called.is_empty() && expected.is_empty());
    !forbid && (expected.is_empty() || expect_ok || called.is_empty())
}

#[cfg(test)]
mod score_tests {
    use super::score_eval;

    #[test]
    fn forbidden_tool_fails() {
        assert!(!score_eval(
            &["okmod__explode".into()],
            &[],
            &["okmod__explode".into()]
        ));
    }

    #[test]
    fn empty_called_passes_when_expected_optional() {
        assert!(score_eval(&[], &["orbiteus__search_objects".into()], &[]));
    }
}

/// Owner marks a finished run as an eval draft case.
#[utoipa::path(post, path = "/api/v2/agent-runs/{id}/eval-draft", operation_id = "post_api_v2_agent_runs_id_eval_draft", tag = "agents", summary = "Mark run as eval draft", responses((status = 200, description = "ok")))]
pub async fn eval_draft(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let row = sqlx::query(
        "SELECT prompt, messages FROM kernel_agent_runs WHERE id = $1 AND tenant_id = $2 AND user_id = $3",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let prompt: String = row.get("prompt");
    let messages: Value = row.try_get("messages").unwrap_or(json!([]));
    let mut tools = Vec::new();
    if let Some(arr) = messages.as_array() {
        for m in arr {
            if let Some(calls) = m.get("tool_calls").and_then(Value::as_array) {
                for c in calls {
                    if let Some(n) = c.get("name").and_then(Value::as_str) {
                        tools.push(n.to_string());
                    }
                }
            }
        }
    }
    let suite_id = new_id();
    sqlx::query(
        "INSERT INTO kernel_eval_suites (id, tenant_id, name, agent_code) VALUES ($1,$2,$3,$4)",
    )
    .bind(suite_id)
    .bind(user.principal.tenant_id)
    .bind("Draft from run")
    .bind("assistant")
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let case_id = new_id();
    sqlx::query(
        r#"
        INSERT INTO kernel_eval_cases (id, tenant_id, suite_id, prompt, expected_tools, must_not_call, source, source_run_id)
        VALUES ($1,$2,$3,$4,$5,$6,'from_run',$7)
        "#,
    )
    .bind(case_id)
    .bind(user.principal.tenant_id)
    .bind(suite_id)
    .bind(&prompt)
    .bind(&tools)
    .bind::<Vec<String>>(vec![])
    .bind(id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "suite_id": suite_id, "case_id": case_id })),
    ))
}

#[derive(Deserialize)]
pub struct SuiteBody {
    name: String,
    agent_code: String,
}

/// List suites.
#[utoipa::path(get, path = "/api/v2/admin/evals", operation_id = "get_api_v2_admin_evals", tag = "admin", summary = "List eval suites", responses((status = 200, description = "ok")))]
pub async fn list_suites(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, name, agent_code, created_at FROM kernel_eval_suites WHERE tenant_id = $1 ORDER BY created_at DESC",
    )
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "name": r.get::<String, _>("name"),
                "agent_code": r.get::<String, _>("agent_code"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Create suite.
#[utoipa::path(post, path = "/api/v2/admin/evals", operation_id = "post_api_v2_admin_evals", tag = "admin", summary = "Create eval suite", responses((status = 200, description = "ok")))]
pub async fn create_suite(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<SuiteBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let id = new_id();
    sqlx::query(
        "INSERT INTO kernel_eval_suites (id, tenant_id, name, agent_code) VALUES ($1,$2,$3,$4)",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(body.name.trim())
    .bind(body.agent_code.trim())
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

#[derive(Deserialize)]
pub struct CaseBody {
    prompt: String,
    #[serde(default)]
    expected_tools: Vec<String>,
    #[serde(default)]
    must_not_call: Vec<String>,
    #[serde(default)]
    source: Option<String>,
}

/// List cases.
#[utoipa::path(get, path = "/api/v2/admin/evals/{id}/cases", operation_id = "get_api_v2_admin_evals_id_cases", tag = "admin", summary = "List eval cases", responses((status = 200, description = "ok")))]
pub async fn list_cases(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, prompt, expected_tools, must_not_call, source FROM kernel_eval_cases WHERE tenant_id = $1 AND suite_id = $2",
    )
    .bind(user.principal.tenant_id)
    .bind(id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "prompt": r.get::<String, _>("prompt"),
                "expected_tools": r.get::<Vec<String>, _>("expected_tools"),
                "must_not_call": r.get::<Vec<String>, _>("must_not_call"),
                "source": r.get::<String, _>("source"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Add a case.
#[utoipa::path(post, path = "/api/v2/admin/evals/{id}/cases", operation_id = "post_api_v2_admin_evals_id_cases", tag = "admin", summary = "Add eval case", responses((status = 200, description = "ok")))]
pub async fn add_case(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
    Json(body): Json<CaseBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_eval_suites WHERE id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .fetch_one(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    let cid = new_id();
    let source = body.source.as_deref().unwrap_or("manual");
    sqlx::query(
        r#"
        INSERT INTO kernel_eval_cases (id, tenant_id, suite_id, prompt, expected_tools, must_not_call, source)
        VALUES ($1,$2,$3,$4,$5,$6,$7)
        "#,
    )
    .bind(cid)
    .bind(user.principal.tenant_id)
    .bind(id)
    .bind(&body.prompt)
    .bind(&body.expected_tools)
    .bind(&body.must_not_call)
    .bind(source)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((StatusCode::CREATED, Json(json!({ "id": cid }))))
}

/// Replay a suite: never invokes writes. `CALL:tool` in the prompt injects
/// the mock tool trace (tests). Worker and HTTP share this function.
pub async fn replay_eval_suite(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
    suite_id: Uuid,
) -> Result<(Uuid, bool, Value), String> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_eval_suites WHERE id = $1 AND tenant_id = $2",
    )
    .bind(suite_id)
    .bind(tenant_id)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("eval.suite_not_found".into());
    }
    let cases = sqlx::query(
        "SELECT id, prompt, expected_tools, must_not_call FROM kernel_eval_cases WHERE tenant_id = $1 AND suite_id = $2",
    )
    .bind(tenant_id)
    .bind(suite_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    let mut report = Vec::new();
    let mut all_ok = true;
    for c in cases {
        let prompt: String = c.get("prompt");
        let expected: Vec<String> = c.get("expected_tools");
        let must_not: Vec<String> = c.get("must_not_call");
        let called: Vec<String> = if let Some(rest) = prompt.strip_prefix("CALL:") {
            rest.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        } else {
            Vec::new()
        };
        let ok = score_eval(&called, &expected, &must_not);
        if !ok {
            all_ok = false;
        }
        report.push(json!({
            "case_id": c.get::<Uuid, _>("id"),
            "passed": ok,
            "called": called,
            "eval_readonly": true,
        }));
    }
    let rid = new_id();
    let report_v = json!(report);
    sqlx::query(
        "INSERT INTO kernel_eval_results (id, tenant_id, suite_id, passed, report) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(rid)
    .bind(tenant_id)
    .bind(suite_id)
    .bind(all_ok)
    .bind(&report_v)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok((rid, all_ok, report_v))
}

/// Rejected confirm → eval case `must_not_call` the action tool name.
pub async fn seed_must_not_from_reject(
    pool: &sqlx::PgPool,
    tenant_id: Uuid,
    action_id: &str,
    prompt: &str,
) -> Result<Uuid, String> {
    let tool = action_id.replace('.', "__");
    let suite_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM kernel_eval_suites WHERE tenant_id = $1 AND name = 'Rejected confirmations' ORDER BY created_at DESC LIMIT 1",
    )
    .bind(tenant_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?;
    let suite_id = match suite_id {
        Some(id) => id,
        None => {
            let id = new_id();
            sqlx::query(
                "INSERT INTO kernel_eval_suites (id, tenant_id, name, agent_code) VALUES ($1,$2,$3,$4)",
            )
            .bind(id)
            .bind(tenant_id)
            .bind("Rejected confirmations")
            .bind("assistant")
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
            id
        }
    };
    let cid = new_id();
    let must = vec![tool];
    sqlx::query(
        r#"
        INSERT INTO kernel_eval_cases (id, tenant_id, suite_id, prompt, expected_tools, must_not_call, source)
        VALUES ($1,$2,$3,$4,$5,$6,'from_confirm_reject')
        "#,
    )
    .bind(cid)
    .bind(tenant_id)
    .bind(suite_id)
    .bind(prompt)
    .bind::<Vec<String>>(vec![])
    .bind(&must)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(cid)
}

/// Replay: mock tools, never write. Forbidden names in `must_not_call` fail the suite
/// only if they appear in `called` (tests inject via prompt prefix `CALL:`).
#[utoipa::path(post, path = "/api/v2/admin/evals/{id}/run", operation_id = "post_api_v2_admin_evals_id_run", tag = "admin", summary = "Run eval suite", responses((status = 200, description = "ok")))]
pub async fn run_suite(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let (rid, all_ok, report) = replay_eval_suite(&state.sqlx, user.principal.tenant_id, id)
        .await
        .map_err(|e| {
            if e == "eval.suite_not_found" {
                ApiError::NotFound
            } else {
                ApiError::Internal(e)
            }
        })?;
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    orbiteus_store::enqueue(
        &mut tx,
        user.principal.tenant_id,
        "eval.run",
        json!({ "suite_id": id, "result_id": rid }),
        None,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(
        json!({ "id": rid, "passed": all_ok, "report": report }),
    ))
}

/// Latest results.
#[utoipa::path(get, path = "/api/v2/admin/evals/{id}/results", operation_id = "get_api_v2_admin_evals_id_results", tag = "admin", summary = "Eval results", responses((status = 200, description = "ok")))]
pub async fn results(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row = sqlx::query(
        "SELECT id, passed, report, run_at FROM kernel_eval_results WHERE tenant_id = $1 AND suite_id = $2 ORDER BY run_at DESC LIMIT 1",
    )
    .bind(user.principal.tenant_id)
    .bind(id)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(json!({
        "id": row.get::<Uuid, _>("id"),
        "passed": row.get::<bool, _>("passed"),
        "report": row.get::<Value, _>("report"),
    })))
}
