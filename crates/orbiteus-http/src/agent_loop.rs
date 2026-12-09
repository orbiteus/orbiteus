//! Kernel LLM loop for agent runs (T41 / F10).

use orbiteus_actions::HandlerRegistry;
use orbiteus_connectors::ConnectorRegistry;
use orbiteus_core::{Actor, AuthMethod, Config, Principal};
use orbiteus_modules::ModuleRegistry;
use orbiteus_rbac::PolicySet;
use redis::aio::ConnectionManager;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::agent_tools::{self, ToolCtx};
use crate::llm::{self, ChatMessage, LlmCred};
use crate::state::AppState;

/// Shared kernel pieces for HTTP and the worker.
pub struct AgentLoopEnv<'a> {
    /// sqlx pool.
    pub pool: &'a PgPool,
    /// Instance config (secrets, timeouts).
    pub cfg: &'a Config,
    /// Outbound HTTP.
    pub http: &'a reqwest::Client,
    /// Modules.
    pub registry: &'a ModuleRegistry,
    /// RBAC.
    pub policies: &'a PolicySet,
    /// Action handlers.
    pub handlers: &'a HandlerRegistry,
    /// Connectors.
    pub connectors: &'a ConnectorRegistry,
    /// Redis clone for invoke/realtime.
    pub redis: ConnectionManager,
    /// Present on the HTTP replica (aggregates).
    pub app: Option<&'a AppState>,
}

impl<'a> AgentLoopEnv<'a> {
    /// Bind an HTTP `AppState`.
    pub fn from_state(state: &'a AppState, redis: ConnectionManager) -> Self {
        Self {
            pool: &state.sqlx,
            cfg: state.cfg.as_ref(),
            http: &state.http,
            registry: state.registry.as_ref(),
            policies: state.policies.as_ref(),
            handlers: state.handlers.as_ref(),
            connectors: state.connectors.as_ref(),
            redis,
            app: Some(state),
        }
    }
}

/// Run the LLM (or mock) loop. Idempotent if already terminal.
pub async fn execute_run(
    env: &AgentLoopEnv<'_>,
    redis: &mut ConnectionManager,
    tenant_id: Uuid,
    run_id: Uuid,
) -> Result<String, String> {
    let row = sqlx::query(
        r#"
        SELECT r.prompt, r.status, r.user_id, r.conversation_id, r.messages,
               r.parent_run_id,
               a.instructions, a.credential_id, a.model, a.allowed_actions,
               a.allowed_tools, a.can_delegate_to, a.max_steps
        FROM kernel_agent_runs r
        JOIN kernel_agents a ON a.id = r.agent_id
        WHERE r.id = $1 AND r.tenant_id = $2
        "#,
    )
    .bind(run_id)
    .bind(tenant_id)
    .fetch_optional(env.pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "run missing".to_string())?;
    let status: String = row.try_get("status").unwrap_or_default();
    if status == "succeeded" || status == "cancelled" {
        let out: Option<String> = sqlx::query_scalar(
            "SELECT output FROM kernel_agent_runs WHERE id = $1 AND tenant_id = $2",
        )
        .bind(run_id)
        .bind(tenant_id)
        .fetch_optional(env.pool)
        .await
        .map_err(|e| e.to_string())?
        .flatten();
        return Ok(out.unwrap_or_default());
    }
    let prompt: String = row.try_get("prompt").unwrap_or_default();
    let user_id: Uuid = row.try_get("user_id").map_err(|e| e.to_string())?;
    let instructions: String = row.try_get("instructions").unwrap_or_default();
    let credential_id: Option<Uuid> = row.try_get("credential_id").ok().flatten();
    let model_override: Option<String> = row.try_get("model").ok().flatten();
    let allowed_actions: Vec<String> = row.try_get("allowed_actions").unwrap_or_default();
    let mut allowed_tools: Vec<String> = row.try_get("allowed_tools").unwrap_or_default();
    if allowed_tools.is_empty() {
        allowed_tools = vec![
            "orbiteus__search_objects".into(),
            "orbiteus__get_object".into(),
            "orbiteus__aggregate_objects".into(),
            "orbiteus__search_knowledge".into(),
        ];
    }
    let can_delegate_to: Vec<String> = row.try_get("can_delegate_to").unwrap_or_default();
    let max_steps: i32 = row.try_get("max_steps").unwrap_or(8);
    let conv: Option<Uuid> = row.try_get("conversation_id").ok().flatten();
    let parent: Option<Uuid> = row.try_get("parent_run_id").ok().flatten();
    let depth = parent_depth(env.pool, parent).await;

    let claimed = sqlx::query(
        "UPDATE kernel_agent_runs SET status = 'running' WHERE id = $1 AND tenant_id = $2 AND status IN ('queued','pending')",
    )
    .bind(run_id)
    .bind(tenant_id)
    .execute(env.pool)
    .await
    .map_err(|e| e.to_string())?;
    if claimed.rows_affected() == 0 {
        let st: String = sqlx::query_scalar(
            "SELECT status FROM kernel_agent_runs WHERE id = $1 AND tenant_id = $2",
        )
        .bind(run_id)
        .bind(tenant_id)
        .fetch_optional(env.pool)
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
        if st == "failed" {
            return Err("run failed".into());
        }
        let out: Option<String> = sqlx::query_scalar(
            "SELECT output FROM kernel_agent_runs WHERE id = $1 AND tenant_id = $2",
        )
        .bind(run_id)
        .bind(tenant_id)
        .fetch_optional(env.pool)
        .await
        .map_err(|e| e.to_string())?
        .flatten();
        return Ok(out.unwrap_or_default());
    }
    emit(
        env,
        redis,
        orbiteus_core::realtime::agent_run_envelope(tenant_id, run_id, "running"),
    )
    .await;

    if let Err(code) = check_budget(env.pool, tenant_id).await {
        fail_run(env, redis, tenant_id, run_id, &code).await?;
        return Err(code);
    }

    let roles = load_roles(env.pool, tenant_id, user_id).await;
    let is_superadmin: bool = sqlx::query_scalar(
        "SELECT is_superadmin FROM kernel_users WHERE id = $1 AND tenant_id = $2",
    )
    .bind(user_id)
    .bind(tenant_id)
    .fetch_optional(env.pool)
    .await
    .ok()
    .flatten()
    .unwrap_or(false);
    let principal = Principal {
        user_id,
        tenant_id,
        actor: Actor::Ai,
        auth: AuthMethod::Bearer,
        is_superadmin,
        request_id: run_id.to_string(),
    };

    let cred = load_cred(env, tenant_id, credential_id, model_override).await;
    let use_mock = match &cred {
        None => true,
        Some(c) => c.api_key.as_deref().unwrap_or("").is_empty() && c.provider != "ollama",
    };

    if use_mock {
        let output = format!("(mock) I received: {prompt}");
        finish_ok(
            env,
            redis,
            tenant_id,
            run_id,
            &output,
            0,
            0,
            json!([{ "role": "assistant", "content": output }]),
        )
        .await?;
        return Ok(output);
    }
    let cred = cred.ok_or_else(|| "llm.credential_missing".to_string())?;

    let mut messages = vec![ChatMessage {
        role: "system".into(),
        content: Some(instructions),
        tool_calls: vec![],
        tool_call_id: None,
        name: None,
    }];
    if let Some(cid) = conv {
        prepend_history(&mut messages, env.pool, tenant_id, cid, run_id).await;
    }
    messages.push(ChatMessage {
        role: "user".into(),
        content: Some(prompt.clone()),
        tool_calls: vec![],
        tool_call_id: None,
        name: None,
    });

    let tool_ctx = ToolCtx {
        env,
        principal: &principal,
        roles: &roles,
        allowed_tools: &allowed_tools,
        allowed_actions: &allowed_actions,
        can_delegate_to: &can_delegate_to,
        run_id,
        eval_readonly: false,
    };
    let tools = agent_tools::specs_for(&tool_ctx);
    let budget = std::time::Duration::from_secs(env.cfg.agent_max_seconds.max(1));
    let inner = run_steps(
        env,
        redis,
        &tool_ctx,
        &cred,
        &tools,
        &mut messages,
        max_steps.clamp(1, 30) as usize,
        tenant_id,
        run_id,
        depth,
        &can_delegate_to,
    );
    match tokio::time::timeout(budget, inner).await {
        Ok(Ok((output, tin, tout))) => {
            let stored = messages_json(&messages);
            finish_ok(env, redis, tenant_id, run_id, &output, tin, tout, stored).await?;
            Ok(output)
        }
        Ok(Err(e)) => {
            fail_run(env, redis, tenant_id, run_id, &e).await?;
            Err(e)
        }
        Err(_) => {
            fail_run(env, redis, tenant_id, run_id, "ai.timeout").await?;
            Err("ai.timeout".into())
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_steps(
    env: &AgentLoopEnv<'_>,
    redis: &mut ConnectionManager,
    tool_ctx: &ToolCtx<'_>,
    cred: &LlmCred,
    tools: &[llm::ToolSpec],
    messages: &mut Vec<ChatMessage>,
    max_steps: usize,
    tenant_id: Uuid,
    run_id: Uuid,
    depth: i32,
    can_delegate_to: &[String],
) -> Result<(String, i32, i32), String> {
    let mut tin = 0i32;
    let mut tout = 0i32;
    let mut last = String::new();
    for _ in 0..max_steps {
        let completion = llm::complete(env.http, cred, messages, tools).await?;
        tin += completion.tokens_in;
        tout += completion.tokens_out;
        if let Some(t) = completion.content.as_deref().filter(|s| !s.is_empty()) {
            last = t.to_string();
            emit(
                env,
                redis,
                orbiteus_core::realtime::agent_run_event(
                    tenant_id,
                    run_id,
                    "running",
                    json!({ "kind": "text_delta", "text": t }),
                ),
            )
            .await;
        }
        if completion.tool_calls.is_empty() {
            if last.is_empty() {
                last = String::from("(empty completion)");
            }
            messages.push(ChatMessage {
                role: "assistant".into(),
                content: Some(last.clone()),
                tool_calls: vec![],
                tool_call_id: None,
                name: None,
            });
            return Ok((last, tin, tout));
        }
        messages.push(ChatMessage {
            role: "assistant".into(),
            content: completion.content.clone(),
            tool_calls: completion.tool_calls.clone(),
            tool_call_id: None,
            name: None,
        });
        for call in &completion.tool_calls {
            emit(
                env,
                redis,
                orbiteus_core::realtime::agent_run_event(
                    tenant_id,
                    run_id,
                    "running",
                    json!({ "kind": "tool_call", "name": call.name }),
                ),
            )
            .await;
            let args: Value = serde_json::from_str(&call.arguments).unwrap_or(json!({}));
            let result = if call.name == "orbiteus__delegate" {
                delegate(
                    env,
                    redis,
                    tool_ctx.principal,
                    can_delegate_to,
                    &args,
                    depth,
                    run_id,
                )
                .await
            } else {
                agent_tools::dispatch(tool_ctx, &call.name, args.clone()).await
            };
            let result = agent_tools::apply_egress(
                tool_ctx,
                &args,
                result,
                &cred.egress_class,
                cred.redact_sensitive,
                cred.max_tool_result_bytes,
            );
            let text = serde_json::to_string(&result).unwrap_or_else(|_| "{}".into());
            emit(
                env,
                redis,
                orbiteus_core::realtime::agent_run_event(
                    tenant_id,
                    run_id,
                    "running",
                    json!({ "kind": "tool_result", "name": call.name }),
                ),
            )
            .await;
            messages.push(ChatMessage {
                role: "tool".into(),
                content: Some(text.clone()),
                tool_calls: vec![],
                tool_call_id: Some(call.id.clone()),
                name: Some(call.name.clone()),
            });
            if result.get("confirmation_required").and_then(Value::as_bool) == Some(true) {
                let summary = result
                    .get("summary")
                    .and_then(Value::as_str)
                    .unwrap_or("Confirmation required");
                last = summary.to_string();
                return Ok((last, tin, tout));
            }
        }
    }
    if last.is_empty() {
        last = String::from("(max steps)");
    }
    Ok((last, tin, tout))
}

async fn delegate(
    env: &AgentLoopEnv<'_>,
    redis: &mut ConnectionManager,
    principal: &Principal,
    allow: &[String],
    args: &Value,
    depth: i32,
    parent: Uuid,
) -> Value {
    if depth >= 3 {
        return json!({ "error": "delegation depth exceeded" });
    }
    let Some(code) = args.get("agent_code").and_then(Value::as_str) else {
        return json!({ "error": "agent_code required" });
    };
    if !allow.iter().any(|c| c == code) {
        return json!({ "error": "auth.forbidden: agent not in can_delegate_to" });
    }
    let Some(prompt) = args.get("prompt").and_then(Value::as_str) else {
        return json!({ "error": "prompt required" });
    };
    let child = orbiteus_core::new_id();
    let agent_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM kernel_agents WHERE tenant_id = $1 AND code = $2 AND active",
    )
    .bind(principal.tenant_id)
    .bind(code)
    .fetch_optional(env.pool)
    .await
    .ok()
    .flatten();
    let Some(agent_id) = agent_id else {
        return json!({ "error": "agent not found" });
    };
    if sqlx::query(
        r#"
        INSERT INTO kernel_agent_runs
          (id, tenant_id, agent_id, user_id, conversation_id, parent_run_id, trigger, status, prompt, messages)
        VALUES ($1,$2,$3,$4,NULL,$5,'delegation','queued',$6,'[]'::jsonb)
        "#,
    )
    .bind(child)
    .bind(principal.tenant_id)
    .bind(agent_id)
    .bind(principal.user_id)
    .bind(parent)
    .bind(prompt)
    .execute(env.pool)
    .await
    .is_err()
    {
        return json!({ "error": "delegate insert failed" });
    }
    match Box::pin(execute_run(env, redis, principal.tenant_id, child)).await {
        Ok(output) => json!({ "output": output, "run_id": child }),
        Err(e) => json!({ "error": e, "run_id": child }),
    }
}

async fn parent_depth(pool: &PgPool, mut parent: Option<Uuid>) -> i32 {
    let mut d = 0;
    while let Some(id) = parent {
        d += 1;
        if d > 8 {
            break;
        }
        parent = sqlx::query_scalar("SELECT parent_run_id FROM kernel_agent_runs WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()
            .flatten();
    }
    d
}

async fn prepend_history(
    messages: &mut Vec<ChatMessage>,
    pool: &PgPool,
    tenant_id: Uuid,
    conv: Uuid,
    run_id: Uuid,
) {
    let rows = sqlx::query(
        r#"
        SELECT prompt, output FROM kernel_agent_runs
        WHERE tenant_id = $1 AND conversation_id = $2 AND id <> $3 AND status = 'succeeded'
        ORDER BY created_at DESC
        LIMIT 10
        "#,
    )
    .bind(tenant_id)
    .bind(conv)
    .bind(run_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut hist = Vec::new();
    for r in rows.into_iter().rev() {
        let p: String = r.try_get("prompt").unwrap_or_default();
        let o: Option<String> = r.try_get("output").ok().flatten();
        hist.push(ChatMessage {
            role: "user".into(),
            content: Some(p),
            tool_calls: vec![],
            tool_call_id: None,
            name: None,
        });
        if let Some(out) = o {
            hist.push(ChatMessage {
                role: "assistant".into(),
                content: Some(out),
                tool_calls: vec![],
                tool_call_id: None,
                name: None,
            });
        }
    }
    let mut out = std::mem::take(messages);
    out.extend(hist);
    *messages = out;
}

async fn load_roles(pool: &PgPool, tenant_id: Uuid, user_id: Uuid) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT role_code FROM kernel_user_roles WHERE tenant_id = $1 AND user_id = $2",
    )
    .bind(tenant_id)
    .bind(user_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}

async fn check_budget(pool: &PgPool, tenant_id: Uuid) -> Result<(), String> {
    let cap: Option<Value> = sqlx::query_scalar(
        "SELECT value FROM kernel_settings WHERE tenant_id = $1 AND key = 'ai.monthly_token_budget'",
    )
    .bind(tenant_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();
    let Some(limit) = cap.and_then(|v| v.as_i64()) else {
        return Ok(());
    };
    if limit <= 0 {
        return Ok(());
    }
    let used: i64 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(SUM(tokens_in + tokens_out), 0)::bigint
        FROM kernel_agent_runs
        WHERE tenant_id = $1
          AND created_at >= date_trunc('month', now())
        "#,
    )
    .bind(tenant_id)
    .fetch_one(pool)
    .await
    .unwrap_or(0);
    if used >= limit {
        Err("ai.budget_exceeded".into())
    } else {
        Ok(())
    }
}

async fn load_cred(
    env: &AgentLoopEnv<'_>,
    tenant_id: Uuid,
    credential_id: Option<Uuid>,
    model_override: Option<String>,
) -> Option<LlmCred> {
    let row = if let Some(id) = credential_id {
        sqlx::query(
            "SELECT provider, base_url, api_key_enc, default_model, egress_class, redact_sensitive, max_tool_result_bytes FROM kernel_ai_credentials WHERE id = $1 AND tenant_id = $2 AND is_active",
        )
        .bind(id)
        .bind(tenant_id)
        .fetch_optional(env.pool)
        .await
        .ok()
        .flatten()
    } else {
        sqlx::query(
            "SELECT provider, base_url, api_key_enc, default_model, egress_class, redact_sensitive, max_tool_result_bytes FROM kernel_ai_credentials WHERE tenant_id = $1 AND is_active ORDER BY is_default DESC, created_at ASC LIMIT 1",
        )
        .bind(tenant_id)
        .fetch_optional(env.pool)
        .await
        .ok()
        .flatten()
    }?;
    let provider: String = row.try_get("provider").ok()?;
    let base = row
        .try_get::<Option<String>, _>("base_url")
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| llm::default_base(&provider).to_string());
    let enc: Option<Vec<u8>> = row.try_get("api_key_enc").ok().flatten();
    let api_key = enc.and_then(|b| {
        orbiteus_auth::crypto::decrypt(env.cfg, &b)
            .ok()
            .and_then(|p| String::from_utf8(p).ok())
    });
    let model = model_override
        .filter(|s| !s.is_empty())
        .or_else(|| row.try_get("default_model").ok())
        .unwrap_or_else(|| "gpt-4o-mini".into());
    Some(LlmCred {
        provider,
        base_url: base,
        api_key,
        model,
        egress_class: row
            .try_get::<String, _>("egress_class")
            .unwrap_or_else(|_| "cloud".into()),
        redact_sensitive: row.try_get("redact_sensitive").unwrap_or(true),
        max_tool_result_bytes: row.try_get("max_tool_result_bytes").unwrap_or(32768),
    })
}

async fn emit(env: &AgentLoopEnv<'_>, redis: &mut ConnectionManager, envelope: Value) {
    if let Some(app) = env.app {
        app.realtime.emit(&envelope);
    }
    crate::realtime::publish(redis, &envelope).await;
}

fn messages_json(messages: &[ChatMessage]) -> Value {
    Value::Array(
        messages
            .iter()
            .map(|m| {
                json!({
                    "role": m.role,
                    "content": m.content,
                    "tool_calls": m.tool_calls.iter().map(|t| json!({
                        "id": t.id, "name": t.name, "arguments": t.arguments
                    })).collect::<Vec<_>>(),
                    "tool_call_id": m.tool_call_id,
                    "name": m.name,
                })
            })
            .collect(),
    )
}

#[allow(clippy::too_many_arguments)]
async fn finish_ok(
    env: &AgentLoopEnv<'_>,
    redis: &mut ConnectionManager,
    tenant_id: Uuid,
    run_id: Uuid,
    output: &str,
    tin: i32,
    tout: i32,
    messages: Value,
) -> Result<(), String> {
    sqlx::query(
        r#"
        UPDATE kernel_agent_runs
        SET status = 'succeeded', output = $3, messages = $4::jsonb,
            tokens_in = $5, tokens_out = $6, finished_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(run_id)
    .bind(tenant_id)
    .bind(output)
    .bind(messages)
    .bind(tin)
    .bind(tout)
    .execute(env.pool)
    .await
    .map_err(|e| e.to_string())?;
    emit(
        env,
        redis,
        orbiteus_core::realtime::agent_run_event(
            tenant_id,
            run_id,
            "succeeded",
            json!({ "kind": "done", "tokens_in": tin, "tokens_out": tout }),
        ),
    )
    .await;
    Ok(())
}

async fn fail_run(
    env: &AgentLoopEnv<'_>,
    redis: &mut ConnectionManager,
    tenant_id: Uuid,
    run_id: Uuid,
    code: &str,
) -> Result<(), String> {
    sqlx::query(
        r#"
        UPDATE kernel_agent_runs
        SET status = 'failed', error = $3::jsonb, finished_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(run_id)
    .bind(tenant_id)
    .bind(json!({ "code": code }))
    .execute(env.pool)
    .await
    .map_err(|e| e.to_string())?;
    emit(
        env,
        redis,
        orbiteus_core::realtime::agent_run_event(
            tenant_id,
            run_id,
            "failed",
            json!({ "kind": "error", "code": code }),
        ),
    )
    .await;
    Ok(())
}

/// Resolve credential for `POST …/test`.
pub async fn test_provider(
    env: &AgentLoopEnv<'_>,
    tenant_id: Uuid,
    credential_id: Uuid,
) -> Result<Value, String> {
    let cred = load_cred(env, tenant_id, Some(credential_id), None)
        .await
        .ok_or_else(|| "not found".to_string())?;
    if cred.api_key.as_deref().unwrap_or("").is_empty() && cred.provider != "ollama" {
        return Ok(json!({ "ok": true, "mock": true, "latency_ms": 1 }));
    }
    let start = std::time::Instant::now();
    let messages = vec![ChatMessage {
        role: "user".into(),
        content: Some("ping".into()),
        tool_calls: vec![],
        tool_call_id: None,
        name: None,
    }];
    llm::complete(env.http, &cred, &messages, &[]).await?;
    Ok(json!({
        "ok": true,
        "mock": false,
        "latency_ms": start.elapsed().as_millis() as u64,
        "provider": cred.provider,
        "model": cred.model,
    }))
}
