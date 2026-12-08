//! Agents + kernel LLM loop (F9/F10, T41).

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use orbiteus_core::{FieldError, new_id};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::admin::AdminUser;
use crate::agent_loop::{self, AgentLoopEnv};
use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

/// Ensure the built-in `assistant` agent exists.
pub async fn ensure_assistant(pool: &sqlx::PgPool, tenant_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO kernel_agents (id, tenant_id, code, name, instructions, is_system)
        VALUES ($1, $2, 'assistant', 'Assistant', 'You are the Orbiteus assistant. Use tools to answer from tenant data.', true)
        ON CONFLICT (tenant_id, code) DO NOTHING
        "#,
    )
    .bind(new_id())
    .bind(tenant_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// GET agents.
pub async fn list(State(state): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    let _ = ensure_assistant(&state.sqlx, user.principal.tenant_id).await;
    let rows = sqlx::query(
        "SELECT id, code, name, instructions, active, is_system, credential_id, model, allowed_actions, allowed_tools, schedule_cron, schedule_tz, schedule_prompt, run_as_user_id, can_delegate_to, max_steps FROM kernel_agents WHERE tenant_id = $1 ORDER BY code",
    )
    .bind(user.principal.tenant_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(agent_json)
        .collect();
    Ok(Json(json!({ "items": items })))
}

fn agent_code_ok(code: &str) -> bool {
    let b = code.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

fn agent_json(r: sqlx::postgres::PgRow) -> Value {
    json!({
        "id": r.get::<Uuid, _>("id"),
        "code": r.get::<String, _>("code"),
        "name": r.get::<String, _>("name"),
        "instructions": r.get::<String, _>("instructions"),
        "active": r.get::<bool, _>("active"),
        "is_system": r.get::<bool, _>("is_system"),
        "credential_id": r.try_get::<Option<Uuid>, _>("credential_id").ok().flatten(),
        "model": r.try_get::<Option<String>, _>("model").ok().flatten(),
        "allowed_actions": r.try_get::<Vec<String>, _>("allowed_actions").unwrap_or_default(),
        "allowed_tools": r.try_get::<Vec<String>, _>("allowed_tools").unwrap_or_default(),
        "schedule_cron": r.try_get::<Option<String>, _>("schedule_cron").ok().flatten(),
        "schedule_tz": r.try_get::<String, _>("schedule_tz").unwrap_or_else(|_| "UTC".into()),
        "schedule_prompt": r.try_get::<Option<String>, _>("schedule_prompt").ok().flatten(),
        "run_as_user_id": r.try_get::<Option<Uuid>, _>("run_as_user_id").ok().flatten(),
        "can_delegate_to": r.try_get::<Vec<String>, _>("can_delegate_to").unwrap_or_default(),
        "max_steps": r.try_get::<i32, _>("max_steps").unwrap_or(8),
    })
}

#[derive(Deserialize)]
pub struct CreateAgent {
    code: String,
    name: String,
    #[serde(default)]
    instructions: Option<String>,
    #[serde(default)]
    allowed_actions: Option<Vec<String>>,
    #[serde(default)]
    allowed_tools: Option<Vec<String>>,
    #[serde(default)]
    schedule_cron: Option<String>,
    #[serde(default)]
    schedule_prompt: Option<String>,
    #[serde(default)]
    run_as_user_id: Option<Uuid>,
    #[serde(default)]
    credential_id: Option<Uuid>,
    #[serde(default)]
    model: Option<String>,
}

/// `POST /api/v2/agents`.
pub async fn create_agent(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<CreateAgent>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let code = body.code.trim().to_lowercase();
    let name = body.name.trim().to_string();
    if !agent_code_ok(&code) {
        return Err(ApiError::Validation(vec![FieldError {
            pointer: "/code".into(),
            message: "lowercase letters, digits, _ or -".into(),
        }]));
    }
    if name.is_empty() {
        return Err(ApiError::Validation(vec![FieldError {
            pointer: "/name".into(),
            message: "required".into(),
        }]));
    }
    let instructions = body
        .instructions
        .unwrap_or_else(|| "You are a tenant assistant.".into());
    let id = new_id();
    let res = sqlx::query(
        r#"
        INSERT INTO kernel_agents (
          id, tenant_id, code, name, instructions, is_system,
          allowed_actions, allowed_tools, schedule_cron, schedule_prompt,
          run_as_user_id, credential_id, model
        )
        VALUES ($1,$2,$3,$4,$5,false,$6,$7,$8,$9,$10,$11,$12)
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(&code)
    .bind(&name)
    .bind(&instructions)
    .bind(body.allowed_actions.unwrap_or_default())
    .bind(body.allowed_tools.unwrap_or_else(|| {
        vec![
            "orbiteus__search_objects".into(),
            "orbiteus__get_object".into(),
            "orbiteus__aggregate_objects".into(),
            "orbiteus__search_knowledge".into(),
        ]
    }))
    .bind(body.schedule_cron.as_deref().filter(|s| !s.is_empty()))
    .bind(body.schedule_prompt.as_deref().filter(|s| !s.is_empty()))
    .bind(body.run_as_user_id)
    .bind(body.credential_id)
    .bind(body.model.as_deref().filter(|s| !s.is_empty()))
    .execute(&state.sqlx)
    .await;
    if let Err(e) = res {
        if e.to_string().contains("kernel_agents") {
            return Err(ApiError::Unique("agent code already exists".into()));
        }
        return Err(ApiError::Internal(e.to_string()));
    }
    let row = sqlx::query(
        "SELECT id, code, name, instructions, active, is_system, credential_id, model, allowed_actions, allowed_tools, schedule_cron, schedule_tz, schedule_prompt, run_as_user_id, can_delegate_to, max_steps FROM kernel_agents WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((StatusCode::CREATED, Json(agent_json(row))))
}

#[derive(Deserialize)]
pub struct PatchAgent {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    instructions: Option<String>,
    #[serde(default)]
    active: Option<bool>,
    #[serde(default)]
    credential_id: Option<Option<Uuid>>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    allowed_actions: Option<Vec<String>>,
    #[serde(default)]
    allowed_tools: Option<Vec<String>>,
    #[serde(default)]
    schedule_cron: Option<String>,
    #[serde(default)]
    schedule_prompt: Option<String>,
    #[serde(default)]
    run_as_user_id: Option<Option<Uuid>>,
    #[serde(default)]
    max_steps: Option<i32>,
    #[serde(default)]
    can_delegate_to: Option<Vec<String>>,
}

/// `PATCH /api/v2/agents/{code}`.
pub async fn patch_agent(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(code): Path<String>,
    Json(body): Json<PatchAgent>,
) -> Result<Json<Value>, ApiError> {
    let row = sqlx::query(
        "SELECT id, name, instructions, active, credential_id, model, allowed_actions, allowed_tools, schedule_cron, schedule_prompt, run_as_user_id, can_delegate_to, max_steps FROM kernel_agents WHERE tenant_id = $1 AND code = $2",
    )
    .bind(user.principal.tenant_id)
    .bind(&code)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let name = body.name.unwrap_or_else(|| row.get::<String, _>("name"));
    let instructions = body
        .instructions
        .unwrap_or_else(|| row.get::<String, _>("instructions"));
    let active = body.active.unwrap_or(row.get::<bool, _>("active"));
    let credential_id = match body.credential_id {
        Some(v) => v,
        None => row.get::<Option<Uuid>, _>("credential_id"),
    };
    let model = body
        .model
        .or_else(|| row.get::<Option<String>, _>("model"));
    let allowed_actions = body
        .allowed_actions
        .unwrap_or_else(|| row.get::<Vec<String>, _>("allowed_actions"));
    let allowed_tools = body
        .allowed_tools
        .unwrap_or_else(|| row.get::<Vec<String>, _>("allowed_tools"));
    let schedule_cron = if body.schedule_cron.is_some() {
        body.schedule_cron.filter(|s| !s.is_empty())
    } else {
        row.get::<Option<String>, _>("schedule_cron")
    };
    let schedule_prompt = if body.schedule_prompt.is_some() {
        body.schedule_prompt.filter(|s| !s.is_empty())
    } else {
        row.get::<Option<String>, _>("schedule_prompt")
    };
    let run_as_user_id = match body.run_as_user_id {
        Some(v) => v,
        None => row.get::<Option<Uuid>, _>("run_as_user_id"),
    };
    let max_steps = body
        .max_steps
        .unwrap_or_else(|| row.get::<i32, _>("max_steps"))
        .clamp(1, 30);
    let can_delegate_to = body
        .can_delegate_to
        .unwrap_or_else(|| row.get::<Vec<String>, _>("can_delegate_to"));
    sqlx::query(
        r#"
        UPDATE kernel_agents SET
          name = $3, instructions = $4, active = $5,
          credential_id = $6, model = $7, allowed_actions = $8, allowed_tools = $9,
          schedule_cron = $10, schedule_prompt = $11, run_as_user_id = $12, max_steps = $13,
          can_delegate_to = $14
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(row.get::<Uuid, _>("id"))
    .bind(user.principal.tenant_id)
    .bind(name.trim())
    .bind(&instructions)
    .bind(active)
    .bind(credential_id)
    .bind(model)
    .bind(&allowed_actions)
    .bind(&allowed_tools)
    .bind(schedule_cron)
    .bind(schedule_prompt)
    .bind(run_as_user_id)
    .bind(max_steps)
    .bind(&can_delegate_to)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let out = sqlx::query(
        "SELECT id, code, name, instructions, active, is_system, credential_id, model, allowed_actions, allowed_tools, schedule_cron, schedule_tz, schedule_prompt, run_as_user_id, can_delegate_to, max_steps FROM kernel_agents WHERE tenant_id = $1 AND code = $2",
    )
    .bind(user.principal.tenant_id)
    .bind(&code)
    .fetch_one(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(agent_json(out)))
}

/// `DELETE /api/v2/agents/{code}` — custom agents only.
pub async fn delete_agent(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(code): Path<String>,
) -> Result<StatusCode, ApiError> {
    let row =
        sqlx::query("SELECT id, is_system FROM kernel_agents WHERE tenant_id = $1 AND code = $2")
            .bind(user.principal.tenant_id)
            .bind(&code)
            .fetch_optional(&state.sqlx)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?
            .ok_or(ApiError::NotFound)?;
    if row.get::<bool, _>("is_system") {
        return Err(ApiError::Forbidden);
    }
    let id = row.get::<Uuid, _>("id");
    sqlx::query("DELETE FROM kernel_agent_runs WHERE agent_id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(user.principal.tenant_id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    sqlx::query("DELETE FROM kernel_agents WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(user.principal.tenant_id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct StartRun {
    prompt: String,
    conversation_id: Option<Uuid>,
}

/// Start a run (mock LLM when no BYOK key).
pub async fn start_run(
    State(state): State<AppState>,
    user: AuthUser,
    Path(code): Path<String>,
    Json(body): Json<StartRun>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let _ = ensure_assistant(&state.sqlx, user.principal.tenant_id).await;
    let row = sqlx::query(
        "SELECT id, instructions FROM kernel_agents WHERE tenant_id = $1 AND code = $2 AND active",
    )
    .bind(user.principal.tenant_id)
    .bind(&code)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    let agent_id: Uuid = row
        .try_get("id")
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let rid = new_id();
    let conv = body.conversation_id.unwrap_or_else(new_id);
    sqlx::query(
        r#"
        INSERT INTO kernel_agent_runs
          (id, tenant_id, agent_id, user_id, conversation_id, trigger, status, prompt, messages)
        VALUES ($1,$2,$3,$4,$5,'chat','queued',$6,$7::jsonb)
        "#,
    )
    .bind(rid)
    .bind(user.principal.tenant_id)
    .bind(agent_id)
    .bind(user.principal.user_id)
    .bind(conv)
    .bind(&body.prompt)
    .bind(json!([{ "role": "user", "content": body.prompt }]))
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut tx = state
        .sqlx
        .begin()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    orbiteus_store::enqueue(
        &mut tx,
        user.principal.tenant_id,
        "agent.run",
        json!({ "run_id": rid }),
        None,
    )
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let mut redis = state.redis.clone();
    let queued = orbiteus_core::realtime::agent_run_envelope(user.principal.tenant_id, rid, "queued");
    state.realtime.emit(&queued);
    crate::realtime::publish(&mut redis, &queued).await;
    let state_bg = state.clone();
    let tenant = user.principal.tenant_id;
    tokio::spawn(async move {
        let mut redis = state_bg.redis.clone();
        let env = AgentLoopEnv::from_state(&state_bg, redis.clone());
        let _ = agent_loop::execute_run(&env, &mut redis, tenant, rid).await;
    });
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "id": rid,
            "status": "queued",
            "conversation_id": conv
        })),
    ))
}

#[derive(Deserialize)]
pub struct RunFilter {
    conversation_id: Option<Uuid>,
    all: Option<bool>,
}

/// List runs.
pub async fn list_runs(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<RunFilter>,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        r#"
        SELECT id, agent_id, status, prompt, output, messages, created_at, conversation_id, tokens_in, tokens_out, error
        FROM kernel_agent_runs
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR conversation_id = $2)
          AND ($3 OR user_id = $4)
        ORDER BY created_at DESC
        LIMIT 50
        "#,
    )
    .bind(user.principal.tenant_id)
    .bind(q.conversation_id)
    .bind(q.all.unwrap_or(false) && user.principal.is_superadmin)
    .bind(user.principal.user_id)
    .fetch_all(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<Uuid, _>("id"),
                "status": r.get::<String, _>("status"),
                "prompt": r.get::<String, _>("prompt"),
                "output": r.get::<Option<String>, _>("output"),
                "messages": r.try_get::<Value, _>("messages").ok().unwrap_or(json!([])),
                "created_at": r.try_get::<time::OffsetDateTime, _>("created_at").ok().map(|t| t.to_string()),
                "conversation_id": r.try_get::<Option<Uuid>, _>("conversation_id").ok().flatten(),
                "tokens_in": r.try_get::<i32, _>("tokens_in").unwrap_or(0),
                "tokens_out": r.try_get::<i32, _>("tokens_out").unwrap_or(0),
                "error": r.try_get::<Option<Value>, _>("error").ok().flatten(),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Get one run.
pub async fn get_run(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row = sqlx::query(
        "SELECT id, status, prompt, output, messages, conversation_id, tokens_in, tokens_out, error FROM kernel_agent_runs WHERE id = $1 AND tenant_id = $2 AND (user_id = $3 OR $4)",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .bind(user.principal.is_superadmin)
    .fetch_optional(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(json!({
        "id": row.get::<Uuid, _>("id"),
        "status": row.get::<String, _>("status"),
        "prompt": row.get::<String, _>("prompt"),
        "output": row.get::<Option<String>, _>("output"),
        "messages": row.get::<Value, _>("messages"),
        "conversation_id": row.try_get::<Option<Uuid>, _>("conversation_id").ok().flatten(),
        "tokens_in": row.try_get::<i32, _>("tokens_in").unwrap_or(0),
        "tokens_out": row.try_get::<i32, _>("tokens_out").unwrap_or(0),
        "error": row.try_get::<Option<Value>, _>("error").ok().flatten(),
    })))
}

/// Cancel.
pub async fn cancel(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    sqlx::query(
        "UPDATE kernel_agent_runs SET status = 'cancelled', finished_at = now() WHERE id = $1 AND tenant_id = $2 AND user_id = $3 AND status IN ('queued','running')",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(user.principal.user_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(json!({ "id": id, "status": "cancelled" })))
}

#[derive(Deserialize)]
pub struct CredBody {
    provider: String,
    label: String,
    default_model: String,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
}

/// Admin credentials (keys never returned).
pub async fn list_credentials(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
) -> Result<Json<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, provider, label, default_model, is_default, is_active, (api_key_enc IS NOT NULL) AS key_set FROM kernel_ai_credentials WHERE tenant_id = $1",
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
                "provider": r.get::<String, _>("provider"),
                "label": r.get::<String, _>("label"),
                "default_model": r.get::<String, _>("default_model"),
                "is_default": r.get::<bool, _>("is_default"),
                "key_set": r.get::<bool, _>("key_set"),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Create credential.
pub async fn create_credential(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Json(body): Json<CredBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let enc = match body.api_key.as_deref() {
        Some(k) if !k.is_empty() => Some(
            orbiteus_auth::crypto::encrypt(&state.cfg, k.as_bytes())
                .map_err(|e| ApiError::Internal(e.to_string()))?,
        ),
        _ => None,
    };
    let id = new_id();
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM kernel_ai_credentials WHERE tenant_id = $1",
    )
    .bind(user.principal.tenant_id)
    .fetch_one(&state.sqlx)
    .await
    .unwrap_or(0);
    sqlx::query(
        r#"
        INSERT INTO kernel_ai_credentials (id, tenant_id, provider, label, base_url, api_key_enc, default_model, is_default)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
        "#,
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .bind(&body.provider)
    .bind(&body.label)
    .bind(&body.base_url)
    .bind(enc.as_deref())
    .bind(&body.default_model)
    .bind(n == 0)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": id, "key_set": enc.is_some() })),
    ))
}

/// Provider ping (1-token). Mock when no key and not Ollama.
pub async fn test_credential(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let env = AgentLoopEnv::from_state(&state, state.redis.clone());
    match agent_loop::test_provider(&env, user.principal.tenant_id, id).await {
        Ok(v) => Ok(Json(v)),
        Err(e) if e == "not found" => Err(ApiError::NotFound),
        Err(e) => Err(ApiError::Internal(e)),
    }
}

/// `DELETE /api/v2/admin/ai/credentials/{id}`.
pub async fn delete_credential(
    State(state): State<AppState>,
    AdminUser(user): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    sqlx::query(
        "UPDATE kernel_agents SET credential_id = NULL WHERE credential_id = $1 AND tenant_id = $2",
    )
    .bind(id)
    .bind(user.principal.tenant_id)
    .execute(&state.sqlx)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    let n = sqlx::query("DELETE FROM kernel_ai_credentials WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(user.principal.tenant_id)
        .execute(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .rows_affected();
    if n == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
