//! Built-in agent tools = MCP tools ∩ allowlist ∩ RBAC (T41).

use orbiteus_actions::{
    ActionError, BuiltinCtx, InvokeContext, builtin_get, builtin_search, can_invoke, invoke,
};
use orbiteus_core::Principal;
use orbiteus_modules::ModuleRegistry;
use orbiteus_rbac::Op;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::agent_loop::AgentLoopEnv;
use crate::llm::ToolSpec;
use crate::objects::scope::to_sql;

/// Dispatch context for one run.
pub struct ToolCtx<'a> {
    /// Kernel env.
    pub env: &'a AgentLoopEnv<'a>,
    /// Run user with `actor = ai`.
    pub principal: &'a Principal,
    /// Cached roles.
    pub roles: &'a [String],
    /// Agent read-tool allowlist.
    pub allowed_tools: &'a [String],
    /// Agent action allowlist (empty = no writes).
    pub allowed_actions: &'a [String],
    /// Delegation targets.
    pub can_delegate_to: &'a [String],
    /// Current run (audit).
    pub run_id: Uuid,
    /// Eval replay must not invoke write actions.
    pub eval_readonly: bool,
}

fn read_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": true,
        "properties": {
            "object": { "type": "string" },
            "id": { "type": "string" },
            "q": { "type": "string" },
            "limit": { "type": "integer" },
            "op": { "type": "string" },
            "field": { "type": "string" },
            "group_by": { "type": "string" },
            "query": { "type": "string" },
            "collection_id": { "type": "string" }
        }
    })
}

fn tool_allowed(list: &[String], name: &str) -> bool {
    list.is_empty() || list.iter().any(|t| t == name) || list.iter().any(|t| t == "*")
}

/// JSON Schema tools for this agent ∩ user.
pub fn specs_for(ctx: &ToolCtx<'_>) -> Vec<ToolSpec> {
    let schema = read_schema();
    let reads = [
        ("orbiteus__list_objects", "List objects this user can read."),
        (
            "orbiteus__search_objects",
            "Search records (capped count, limit ≤ 100).",
        ),
        ("orbiteus__get_object", "Get one record by object and id."),
        (
            "orbiteus__aggregate_objects",
            "Aggregate records (count/sum/avg/min/max).",
        ),
        (
            "orbiteus__search_knowledge",
            "Search company documents the user may read.",
        ),
        (
            "orbiteus__semantic_search_objects",
            "Semantic search over records with embed_fields.",
        ),
    ];
    let mut out = Vec::new();
    for (name, desc) in reads {
        if tool_allowed(ctx.allowed_tools, name) {
            out.push(ToolSpec {
                name: name.into(),
                description: desc.into(),
                parameters: schema.clone(),
            });
        }
    }
    if !ctx.can_delegate_to.is_empty() {
        out.push(ToolSpec {
            name: "orbiteus__delegate".into(),
            description: "Delegate a prompt to another agent code.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "agent_code": { "type": "string" },
                    "prompt": { "type": "string" }
                },
                "required": ["agent_code", "prompt"]
            }),
        });
    }
    for m in ctx.env.registry.modules.values() {
        for action in &m.actions.action {
            if ctx.allowed_actions.is_empty() {
                continue;
            }
            if !ctx.allowed_actions.iter().any(|id| id == &action.id) {
                continue;
            }
            if !can_invoke(ctx.env.policies, ctx.principal, ctx.roles, action) {
                continue;
            }
            let parameters = match &action.input_schema {
                Value::Object(_) => action.input_schema.clone(),
                _ => json!({ "type": "object" }),
            };
            out.push(ToolSpec {
                name: action.id.replace('.', "__"),
                description: action.description.clone(),
                parameters,
            });
        }
    }
    out
}

fn object_restricted_reg(registry: &ModuleRegistry, object: &str) -> bool {
    let Some((module, name)) = object.split_once('.') else {
        return false;
    };
    registry
        .object(module, name)
        .is_some_and(|(_, m)| m.restricted_egress)
}

fn redact_sensitive_reg(registry: &ModuleRegistry, v: &mut Value) {
    let mut names = Vec::new();
    for m in registry.modules.values() {
        for model in &m.models {
            for f in &model.field {
                if f.sensitive {
                    names.push(f.name.clone());
                }
            }
        }
    }
    fn walk(v: &mut Value, names: &[String]) {
        match v {
            Value::Object(map) => {
                for (k, child) in map.iter_mut() {
                    if names.iter().any(|n| n == k) {
                        *child = json!("***");
                    } else {
                        walk(child, names);
                    }
                }
            }
            Value::Array(arr) => {
                for child in arr {
                    walk(child, names);
                }
            }
            _ => {}
        }
    }
    walk(v, &names);
}

/// Apply egress using the module registry (LLM loop and MCP).
pub fn apply_egress_registry(
    registry: &ModuleRegistry,
    args: &Value,
    mut result: Value,
    egress_class: &str,
    redact: bool,
    max_bytes: i32,
) -> Value {
    if let Some(object) = args.get("object").and_then(Value::as_str)
        && object_restricted_reg(registry, object)
        && egress_class == "cloud"
    {
        return err("egress.restricted");
    }
    if redact {
        redact_sensitive_reg(registry, &mut result);
    }
    let Ok(text) = serde_json::to_string(&result) else {
        return result;
    };
    let cap = max_bytes.max(64) as usize;
    if text.len() > cap {
        return json!({ "error": "egress.truncated", "preview": &text[..cap] });
    }
    result
}

/// Apply credential egress to a tool result (T46).
pub fn apply_egress(
    ctx: &ToolCtx<'_>,
    args: &Value,
    result: Value,
    egress_class: &str,
    redact: bool,
    max_bytes: i32,
) -> Value {
    apply_egress_registry(
        ctx.env.registry,
        args,
        result,
        egress_class,
        redact,
        max_bytes,
    )
}

/// Run one tool; JSON result always (errors as `{ "error": ... }`).
pub async fn dispatch(ctx: &ToolCtx<'_>, name: &str, args: Value) -> Value {
    if ctx.eval_readonly
        && !name.starts_with("orbiteus__search")
        && !name.starts_with("orbiteus__get")
        && !name.starts_with("orbiteus__list")
        && !name.starts_with("orbiteus__aggregate")
        && !name.starts_with("orbiteus__semantic")
    {
        return err("eval.readonly");
    }
    match name {
        "orbiteus__list_objects" => list_objects(ctx),
        "orbiteus__search_objects" => search_objects(ctx, &args).await,
        "orbiteus__get_object" => get_object(ctx, &args).await,
        "orbiteus__aggregate_objects" => aggregate_objects(ctx, &args).await,
        "orbiteus__search_knowledge" => search_knowledge(ctx, &args).await,
        "orbiteus__semantic_search_objects" => semantic_search(ctx, &args).await,
        "orbiteus__delegate" => json!({
            "delegate": true,
            "agent_code": args.get("agent_code"),
            "prompt": args.get("prompt")
        }),
        other => invoke_action(ctx, other, args).await,
    }
}

fn err(msg: &str) -> Value {
    json!({ "error": msg })
}

fn ai_visible(ctx: &ToolCtx<'_>, object: &str) -> Result<(), Value> {
    let Some((module, name)) = object.split_once('.') else {
        return Err(err("object.not_found"));
    };
    let Some((_, model)) = ctx.env.registry.object(module, name) else {
        return Err(err("object.not_found"));
    };
    if !model.ai_visible {
        return Err(err("auth.forbidden"));
    }
    Ok(())
}

fn list_objects(ctx: &ToolCtx<'_>) -> Value {
    let mut items = Vec::new();
    for m in ctx.env.registry.modules.values() {
        for model in &m.models {
            if !model.ai_visible {
                continue;
            }
            let object = format!("{}.{}", m.name, model.object);
            if ctx
                .env
                .policies
                .can(ctx.principal, ctx.roles, &object, Op::Read)
            {
                items.push(json!({ "id": object, "label": model.label }));
            }
        }
    }
    json!({ "items": items })
}

fn builtin_ctx<'a>(ctx: &'a ToolCtx<'a>) -> BuiltinCtx<'a> {
    BuiltinCtx {
        pool: ctx.env.pool,
        policies: ctx.env.policies,
        roles: ctx.roles,
        principal: ctx.principal,
    }
}

async fn search_objects(ctx: &ToolCtx<'_>, args: &Value) -> Value {
    let Some(object) = args.get("object").and_then(Value::as_str) else {
        return err("validation.failed");
    };
    if let Err(e) = ai_visible(ctx, object) {
        return e;
    }
    let mut params = args.clone();
    if let Some(obj) = params.as_object_mut() {
        obj.remove("object");
        let limit = obj
            .get("limit")
            .and_then(Value::as_i64)
            .unwrap_or(50)
            .clamp(1, 100);
        obj.insert("limit".into(), json!(limit));
        obj.insert("count".into(), json!("capped"));
    }
    match builtin_search(&builtin_ctx(ctx), ctx.env.registry, object, &params).await {
        Ok(v) => v,
        Err(e) => err(&e.to_string()),
    }
}

async fn get_object(ctx: &ToolCtx<'_>, args: &Value) -> Value {
    let Some(object) = args.get("object").and_then(Value::as_str) else {
        return err("validation.failed");
    };
    if let Err(e) = ai_visible(ctx, object) {
        return e;
    }
    match builtin_get(&builtin_ctx(ctx), ctx.env.registry, object, args).await {
        Ok(v) => v,
        Err(e) => err(&e.to_string()),
    }
}

async fn aggregate_objects(ctx: &ToolCtx<'_>, args: &Value) -> Value {
    let Some(object) = args.get("object").and_then(Value::as_str) else {
        return err("validation.failed");
    };
    if let Err(e) = ai_visible(ctx, object) {
        return e;
    }
    let Some(app) = ctx.env.app else {
        return err("aggregate unavailable in worker without AppState; use search");
    };
    let Some((module, name)) = object.split_once('.') else {
        return err("object.not_found");
    };
    let mut map = std::collections::HashMap::new();
    if let Some(op) = args.get("op").and_then(Value::as_str) {
        map.insert("op".into(), op.to_string());
    }
    if let Some(f) = args.get("field").and_then(Value::as_str) {
        map.insert("field".into(), f.to_string());
    }
    if let Some(g) = args.get("group_by").and_then(Value::as_str) {
        map.insert("group_by".into(), g.to_string());
    }
    let user = crate::auth::extract::AuthUser {
        principal: ctx.principal.clone(),
        session_id: None,
    };
    match crate::objects::aggregate_run(app, &user, module, name, &map).await {
        Ok(axum::Json(v)) => v,
        Err(e) => err(&format!("{e:?}")),
    }
}

async fn search_knowledge(ctx: &ToolCtx<'_>, args: &Value) -> Value {
    if !ctx
        .env
        .policies
        .can(ctx.principal, ctx.roles, "knowledge.document", Op::Read)
    {
        return err("auth.forbidden");
    }
    let Some(query) = args.get("query").and_then(Value::as_str) else {
        return err("validation.failed");
    };
    let collection_id = args
        .get("collection_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok());
    let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(8);
    let scope = to_sql(
        ctx.env
            .policies
            .scope(ctx.principal, ctx.roles, "knowledge.document", Op::Read),
        ctx.principal,
        ctx.roles,
    );
    match orbiteus_knowledge::search(
        ctx.env.pool,
        ctx.env.http,
        ctx.env.cfg,
        ctx.principal.tenant_id,
        query,
        collection_id,
        limit,
        scope,
        true,
    )
    .await
    {
        Ok(out) => serde_json::to_value(out).unwrap_or(json!({})),
        Err(e) => err(&e.to_string()),
    }
}

async fn semantic_search(ctx: &ToolCtx<'_>, args: &Value) -> Value {
    let Some(object) = args.get("object").and_then(Value::as_str) else {
        return err("validation.failed");
    };
    if let Err(e) = ai_visible(ctx, object) {
        return e;
    }
    let Some(query) = args.get("query").and_then(Value::as_str) else {
        return err("validation.failed");
    };
    let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(8);
    match orbiteus_knowledge::search_records(
        ctx.env.pool,
        ctx.env.http,
        ctx.env.cfg,
        ctx.principal.tenant_id,
        object,
        query,
        limit,
    )
    .await
    {
        Ok(out) => serde_json::to_value(out).unwrap_or(json!({})),
        Err(e) => err(&e.to_string()),
    }
}

async fn invoke_action(ctx: &ToolCtx<'_>, tool: &str, mut args: Value) -> Value {
    let action_id = tool.replace("__", ".");
    if ctx.allowed_actions.is_empty() || !ctx.allowed_actions.iter().any(|id| id == &action_id) {
        return err("auth.forbidden: action not on agent allowlist");
    }
    let confirm_token = args
        .as_object_mut()
        .and_then(|m| m.remove("confirm_token"))
        .and_then(|v| v.as_str().map(str::to_string));
    let invoke_ctx = InvokeContext {
        pool: ctx.env.pool,
        registry: ctx.env.registry,
        policies: ctx.env.policies,
        roles: ctx.roles,
        principal: ctx.principal,
        timeout: std::time::Duration::from_millis(ctx.env.cfg.action_timeout_ms),
        handlers: ctx.env.handlers,
        connectors: ctx.env.connectors,
        http: ctx.env.http,
        cfg: ctx.env.cfg,
        mcp_client: Some(json!({
            "name": "orbiteus-agent",
            "run_id": ctx.run_id
        })),
        redis: ctx.env.redis.clone(),
        llm: None,
    };
    match invoke(&invoke_ctx, &action_id, args, confirm_token.as_deref()).await {
        Ok(ok) => json!({
            "run_id": ok.run_id,
            "status": ok.status,
            "output": ok.output,
        }),
        Err(ActionError::ConfirmationRequired {
            summary,
            confirm_token,
            ..
        }) => json!({
            "confirmation_required": true,
            "summary": summary,
            "confirm_token": confirm_token,
        }),
        Err(e) => err(&e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::tool_allowed;

    #[test]
    fn empty_read_allowlist_allows_reads() {
        assert!(tool_allowed(&[], "orbiteus__search_objects"));
    }

    #[test]
    fn explicit_allowlist_filters() {
        let list = vec!["orbiteus__get_object".into()];
        assert!(tool_allowed(&list, "orbiteus__get_object"));
        assert!(!tool_allowed(&list, "orbiteus__search_objects"));
    }
}
