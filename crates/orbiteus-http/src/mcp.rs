//! Streamable HTTP MCP at `/mcp` (T17, spec 25).

use std::sync::Arc;

use axum::Json;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::header::WWW_AUTHENTICATE;
use axum::http::{HeaderValue, request::Parts};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use orbiteus_actions::{
    ActionError, BuiltinCtx, InvokeContext, builtin_get, builtin_search, can_invoke, invoke,
};
use orbiteus_core::{Actor, AuthMethod};
use rmcp::ErrorData as McpError;
use rmcp::handler::server::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    JsonObject, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    ToolAnnotations,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use serde_json::{Value, json};

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::objects::schema::readable_objects;
use crate::state::AppState;

/// Streamable HTTP service (mount at `/mcp`).
pub fn service(state: AppState) -> StreamableHttpService<OrbiteusMcp, LocalSessionManager> {
    StreamableHttpService::new(
        move || {
            Ok(OrbiteusMcp {
                state: state.clone(),
            })
        },
        Arc::new(LocalSessionManager::default()),
        StreamableHttpServerConfig::default()
            .with_json_response(true)
            .with_sse_keep_alive(None),
    )
}

/// 401 on `/mcp` unless `Authorization: Bearer orb_pat_…`.
pub async fn mcp_auth(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if !req.uri().path().starts_with("/mcp") {
        return next.run(req).await;
    }
    let (mut parts, body) = req.into_parts();
    match AuthUser::from_request_parts(&mut parts, &state).await {
        Ok(user)
            if user.principal.auth == AuthMethod::Pat
                || (user.principal.auth == AuthMethod::Bearer
                    && user.principal.actor == Actor::Ai) =>
        {
            parts.extensions.insert(user);
            next.run(Request::from_parts(parts, body)).await
        }
        _ => mcp_unauth(&state),
    }
}

fn mcp_unauth(state: &AppState) -> Response {
    let meta = format!(
        "Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource\"",
        state.cfg.public_url.trim_end_matches('/')
    );
    let (status, problem) = ApiError::Unauthenticated.problem(&crate::request_id::current());
    let mut res = (status, Json(problem)).into_response();
    res.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    if let Ok(v) = HeaderValue::from_str(&meta) {
        res.headers_mut().insert(WWW_AUTHENTICATE, v);
    }
    res
}

#[derive(Clone)]
pub struct OrbiteusMcp {
    state: AppState,
}

impl ServerHandler for OrbiteusMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new(
                self.state.cfg.identity.slug.clone(),
                env!("CARGO_PKG_VERSION"),
            ),
        )
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        let user = user_from(&context)?;
        let roles = self
            .state
            .role_cache
            .get(user.principal.tenant_id, user.principal.user_id)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let mut tools = Vec::new();
        for m in self.state.registry.modules.values() {
            for action in &m.actions.action {
                if !can_invoke(&self.state.policies, &user.principal, &roles, action) {
                    continue;
                }
                tools.push(action_tool(action));
            }
        }
        if !readable_objects(&self.state, &user.principal, &roles, true).is_empty() {
            tools.extend(read_tools());
            tools.push(semantic_tool());
        }
        if self.state.policies.can(
            &user.principal,
            &roles,
            "knowledge.document",
            orbiteus_rbac::Op::Read,
        ) {
            tools.push(knowledge_search_tool());
        }
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let user = user_from(&context)?;
        let args = request
            .arguments
            .clone()
            .map(Value::Object)
            .unwrap_or_else(|| json!({}));
        let result = match request.name.as_ref() {
            "orbiteus__list_objects" => self.list_objects(&user).await,
            "orbiteus__search_objects" => self.search_objects(&user, &args).await,
            "orbiteus__get_object" => self.get_object(&user, &args).await,
            "orbiteus__search_knowledge" => self.search_knowledge(&user, &args).await,
            "orbiteus__aggregate_objects" => self.aggregate_objects(&user, &args).await,
            "orbiteus__semantic_search_objects" => self.semantic_search_objects(&user, &args).await,
            other => {
                self.invoke_action(&user, other, args.clone(), &context)
                    .await
            }
        };
        Ok(self.egress_mcp(&args, result).into())
    }
}

impl OrbiteusMcp {
    /// External MCP clients are outside the kernel: treat payloads as `cloud`.
    fn egress_mcp(&self, args: &Value, result: CallToolResult) -> CallToolResult {
        let Some(raw) = result.structured_content.clone() else {
            return result;
        };
        let v = crate::agent_tools::apply_egress_registry(
            &self.state.registry,
            args,
            raw,
            "cloud",
            true,
            32768,
        );
        if v.get("error").and_then(Value::as_str) == Some("egress.restricted") {
            return err_text(
                "egress.restricted: object cannot leave the tenant toward a cloud client",
            );
        }
        tool_ok(v)
    }

    async fn roles(&self, user: &AuthUser) -> Result<Vec<String>, McpError> {
        self.state
            .role_cache
            .get(user.principal.tenant_id, user.principal.user_id)
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))
    }

    async fn list_objects(&self, user: &AuthUser) -> CallToolResult {
        let Ok(roles) = self.roles(user).await else {
            return err_text("internal: role cache");
        };
        let items = readable_objects(&self.state, &user.principal, &roles, true);
        tool_ok(json!({ "items": items }))
    }

    async fn search_objects(&self, user: &AuthUser, args: &Value) -> CallToolResult {
        let Some(object) = args.get("object").and_then(Value::as_str) else {
            return err_text("validation.failed: Validation failed");
        };
        if let Err(e) = self.ensure_ai_visible(object) {
            return e;
        }
        let Ok(roles) = self.roles(user).await else {
            return err_text("internal: role cache");
        };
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
        let ctx = BuiltinCtx {
            pool: &self.state.sqlx,
            policies: &self.state.policies,
            roles: &roles,
            principal: &user.principal,
        };
        match builtin_search(&ctx, &self.state.registry, object, &params).await {
            Ok(v) => tool_ok(v),
            Err(e) => action_err(e),
        }
    }

    async fn search_knowledge(&self, user: &AuthUser, args: &Value) -> CallToolResult {
        let Some(query) = args.get("query").and_then(Value::as_str) else {
            return err_text("validation.failed: Validation failed");
        };
        let Ok(roles) = self.roles(user).await else {
            return err_text("internal: role cache");
        };
        if !self.state.policies.can(
            &user.principal,
            &roles,
            "knowledge.document",
            orbiteus_rbac::Op::Read,
        ) {
            return err_text("auth.forbidden: Forbidden");
        }
        let collection_id = args
            .get("collection_id")
            .and_then(|v| v.as_str())
            .and_then(|s| uuid::Uuid::parse_str(s).ok());
        let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(8);
        let scope = crate::objects::scope::to_sql(
            self.state.policies.scope(
                &user.principal,
                &roles,
                "knowledge.document",
                orbiteus_rbac::Op::Read,
            ),
            &user.principal,
            &roles,
        );
        match orbiteus_knowledge::search(
            &self.state.sqlx,
            &self.state.http,
            &self.state.cfg,
            user.principal.tenant_id,
            query,
            collection_id,
            limit,
            scope,
            true,
        )
        .await
        {
            Ok(out) => {
                crate::metrics::inc_knowledge_searches();
                tool_ok(serde_json::to_value(out).unwrap_or(json!({})))
            }
            Err(e) => err_text(&e.to_string()),
        }
    }

    async fn get_object(&self, user: &AuthUser, args: &Value) -> CallToolResult {
        let Some(object) = args.get("object").and_then(Value::as_str) else {
            return err_text("validation.failed: Validation failed");
        };
        if let Err(e) = self.ensure_ai_visible(object) {
            return e;
        }
        let Ok(roles) = self.roles(user).await else {
            return err_text("internal: role cache");
        };
        let ctx = BuiltinCtx {
            pool: &self.state.sqlx,
            policies: &self.state.policies,
            roles: &roles,
            principal: &user.principal,
        };
        match builtin_get(&ctx, &self.state.registry, object, args).await {
            Ok(v) => tool_ok(v),
            Err(e) => action_err(e),
        }
    }

    async fn invoke_action(
        &self,
        user: &AuthUser,
        tool: &str,
        mut args: Value,
        context: &RequestContext<RoleServer>,
    ) -> CallToolResult {
        let action_id = tool.replace("__", ".");
        let confirm_token = args
            .as_object_mut()
            .and_then(|m| m.remove("confirm_token"))
            .and_then(|v| v.as_str().map(str::to_string));
        let Ok(roles) = self.roles(user).await else {
            return err_text("internal: role cache");
        };
        let mcp_client = context.client_info().map(|info| {
            json!({
                "name": info.name,
                "version": info.version,
            })
        });
        let ctx = InvokeContext {
            pool: &self.state.sqlx,
            registry: &self.state.registry,
            policies: &self.state.policies,
            roles: &roles,
            principal: &user.principal,
            timeout: std::time::Duration::from_millis(self.state.cfg.action_timeout_ms),
            handlers: &self.state.handlers,
            connectors: &self.state.connectors,
            http: &self.state.http,
            cfg: &self.state.cfg,
            mcp_client,
            redis: self.state.redis.clone(),
            llm: None,
        };
        match invoke(&ctx, &action_id, args, confirm_token.as_deref()).await {
            Ok(ok) => tool_ok(json!({
                "run_id": ok.run_id,
                "status": ok.status,
                "output": ok.output,
            })),
            Err(ActionError::ConfirmationRequired {
                summary,
                confirm_token,
                ..
            }) => {
                let text = format!(
                    "CONFIRMATION REQUIRED. Ask the user to confirm: \"{summary}\".\n\
If they confirm, call this tool again with the same arguments and\n\
\"confirm_token\": \"{confirm_token}\"."
                );
                CallToolResult::success(vec![ContentBlock::text(text)])
            }
            Err(e) => action_err(e),
        }
    }

    async fn aggregate_objects(&self, user: &AuthUser, args: &Value) -> CallToolResult {
        let Some(object) = args.get("object").and_then(Value::as_str) else {
            return err_text("validation.failed: Validation failed");
        };
        if let Err(e) = self.ensure_ai_visible(object) {
            return e;
        }
        let Some((module, name)) = object.split_once('.') else {
            return err_text("object.not_found: Not found");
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
        if let Some(l) = args.get("limit") {
            map.insert("limit".into(), l.to_string());
        }
        match crate::objects::aggregate_run(&self.state, user, module, name, &map).await {
            Ok(Json(v)) => tool_ok(v),
            Err(e) => err_text(&format!("{e:?}")),
        }
    }

    async fn semantic_search_objects(&self, user: &AuthUser, args: &Value) -> CallToolResult {
        let Some(object) = args.get("object").and_then(Value::as_str) else {
            return err_text("validation.failed: Validation failed");
        };
        if let Err(e) = self.ensure_ai_visible(object) {
            return e;
        }
        let Some((_, model)) = object
            .split_once('.')
            .and_then(|(m, n)| self.state.registry.object(m, n))
        else {
            return err_text("object.not_found: Not found");
        };
        if model.embed_fields.is_empty() {
            return err_text("object.not_found: Not found");
        }
        let Some(query) = args.get("query").and_then(Value::as_str) else {
            return err_text("validation.failed: Validation failed");
        };
        let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(8);
        match orbiteus_knowledge::search_records(
            &self.state.sqlx,
            &self.state.http,
            &self.state.cfg,
            user.principal.tenant_id,
            object,
            query,
            limit,
        )
        .await
        {
            Ok(out) => tool_ok(serde_json::to_value(out).unwrap_or(json!({}))),
            Err(e) => err_text(&e.to_string()),
        }
    }

    fn ensure_ai_visible(&self, object: &str) -> Result<(), CallToolResult> {
        let Some((module, name)) = object.split_once('.') else {
            return Err(err_text("object.not_found: Not found"));
        };
        let Some((_, model)) = self.state.registry.object(module, name) else {
            return Err(err_text("object.not_found: Not found"));
        };
        if !model.ai_visible {
            return Err(err_text("auth.forbidden: Forbidden"));
        }
        Ok(())
    }
}

fn user_from(ctx: &RequestContext<RoleServer>) -> Result<AuthUser, McpError> {
    let parts = ctx
        .extensions
        .get::<Parts>()
        .ok_or_else(|| McpError::internal_error("missing http request parts", None))?;
    parts
        .extensions
        .get::<AuthUser>()
        .cloned()
        .ok_or_else(|| McpError::invalid_request("unauthenticated", None))
}

fn action_tool(action: &orbiteus_modules::ActionDef) -> Tool {
    let name = action.id.replace('.', "__");
    let mut description = action.description.clone();
    let mut schema = match &action.input_schema {
        Value::Object(m) => m.clone(),
        _ => JsonObject::from_iter([("type".into(), json!("object"))]),
    };
    if action.confirm {
        description.push_str(" Requires confirmation.");
        if let Some(Value::Object(props)) = schema.get_mut("properties") {
            props.insert("confirm_token".into(), json!({ "type": "string" }));
        } else {
            schema.insert(
                "properties".into(),
                json!({ "confirm_token": { "type": "string" } }),
            );
        }
    }
    let readonly = action.handler == "builtin:search" || action.handler == "builtin:get";
    Tool::new(name, description, Arc::new(schema))
        .with_title(action.title.clone())
        .with_annotations(
            ToolAnnotations::new()
                .destructive(action.confirm)
                .read_only(readonly),
        )
}

fn read_tools() -> Vec<Tool> {
    let obj = Arc::new(JsonObject::from_iter([
        ("type".into(), json!("object")),
        ("additionalProperties".into(), json!(true)),
    ]));
    vec![
        Tool::new(
            "orbiteus__list_objects",
            "List objects this user can read.",
            obj.clone(),
        )
        .with_annotations(ToolAnnotations::new().read_only(true)),
        Tool::new(
            "orbiteus__search_objects",
            "Search records (capped count, limit ≤ 100).",
            obj.clone(),
        )
        .with_annotations(ToolAnnotations::new().read_only(true)),
        Tool::new(
            "orbiteus__get_object",
            "Get one record by object and id.",
            obj.clone(),
        )
        .with_annotations(ToolAnnotations::new().read_only(true)),
        Tool::new(
            "orbiteus__aggregate_objects",
            "Aggregate records (count/sum/avg/min/max).",
            obj,
        )
        .with_annotations(ToolAnnotations::new().read_only(true)),
    ]
}

fn semantic_tool() -> Tool {
    let schema = Arc::new(JsonObject::from_iter([
        ("type".into(), json!("object")),
        (
            "properties".into(),
            json!({
                "object": { "type": "string" },
                "query": { "type": "string" },
                "limit": { "type": "integer" }
            }),
        ),
        ("required".into(), json!(["object", "query"])),
    ]));
    Tool::new(
        "orbiteus__semantic_search_objects",
        "Semantic search over records with embed_fields (limit ≤ 10).",
        schema,
    )
    .with_annotations(ToolAnnotations::new().read_only(true))
}

fn knowledge_search_tool() -> Tool {
    let schema = Arc::new(JsonObject::from_iter([
        ("type".into(), json!("object")),
        (
            "properties".into(),
            json!({
                "query": { "type": "string" },
                "collection_id": { "type": "string", "format": "uuid" },
                "limit": { "type": "integer" }
            }),
        ),
        ("required".into(), json!(["query"])),
    ]));
    Tool::new(
        "orbiteus__search_knowledge",
        "Search company documents the user may read. Returns text passages with document titles. Cite document_title in answers.",
        schema,
    )
    .with_annotations(ToolAnnotations::new().read_only(true))
}

fn tool_ok(v: Value) -> CallToolResult {
    let text = serde_json::to_string(&v).unwrap_or_else(|_| "{}".into());
    let mut r = CallToolResult::success(vec![ContentBlock::text(text)]);
    r.structured_content = Some(v);
    r
}

fn err_text(msg: &str) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(msg.to_string())])
}

fn action_err(e: ActionError) -> CallToolResult {
    let msg = match &e {
        ActionError::NotFound => "action.not_found: Not found",
        ActionError::Forbidden => "auth.forbidden: Forbidden",
        ActionError::Validation(_) => "validation.failed: Validation failed",
        ActionError::ConfirmationMismatch => "action.confirmation_mismatch: Confirmation mismatch",
        ActionError::Precondition { .. } => "precondition.failed: Precondition failed",
        ActionError::Timeout => "action.timeout: Action timed out",
        ActionError::Unique => "unique.violation: Conflict",
        ActionError::ObjectNotFound => "object.not_found: Not found",
        ActionError::Unsupported(_) => "internal: Internal error",
        ActionError::Internal(_) => "internal: Internal error",
        ActionError::ConfirmationRequired { .. } => unreachable!("mapped earlier"),
        ActionError::Domain { code, message } => return err_text(&format!("{code}: {message}")),
    };
    err_text(msg)
}
