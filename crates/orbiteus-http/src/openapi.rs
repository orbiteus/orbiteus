//! `/api/v2/openapi.json` — OpenAPI 3.1, static kernel + dynamic objects/actions.

use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use utoipa::openapi::{InfoBuilder, OpenApiBuilder};

use crate::error::ApiError;
use crate::state::AppState;

fn field_schema(f: &orbiteus_modules::FieldDef) -> Value {
    let mut s = match f.ty {
        orbiteus_modules::FieldType::String
        | orbiteus_modules::FieldType::Text
        | orbiteus_modules::FieldType::Enum => {
            json!({ "type": "string" })
        }
        orbiteus_modules::FieldType::Int => json!({ "type": "integer" }),
        orbiteus_modules::FieldType::Decimal => json!({ "type": "number" }),
        orbiteus_modules::FieldType::Bool => json!({ "type": "boolean" }),
        orbiteus_modules::FieldType::Uuid | orbiteus_modules::FieldType::Ref => {
            json!({ "type": "string", "format": "uuid" })
        }
        orbiteus_modules::FieldType::Date => json!({ "type": "string", "format": "date" }),
        orbiteus_modules::FieldType::Datetime => json!({ "type": "string", "format": "date-time" }),
        orbiteus_modules::FieldType::Json => json!({}),
    };
    if let Some(max) = f.max_length {
        s["maxLength"] = max.into();
    }
    if let Some(vals) = &f.values {
        s["enum"] = json!(vals);
    }
    s
}

fn object_schema(model: &orbiteus_modules::ObjectModel) -> Value {
    let mut props = serde_json::Map::new();
    let mut required = Vec::new();
    for f in &model.field {
        props.insert(f.name.clone(), field_schema(f));
        if f.required {
            required.push(Value::String(f.name.clone()));
        }
    }
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": props,
        "required": required,
    })
}

fn static_paths() -> Value {
    json!({
        "/health/live": { "get": { "summary": "Liveness", "responses": { "200": { "description": "ok" } } } },
        "/health/ready": { "get": { "summary": "Readiness", "responses": { "200": { "description": "ok" }, "503": { "description": "down" } } } },
        "/api/v2/system/status": { "get": { "summary": "System status", "responses": { "200": { "description": "tiles" } } } },
        "/.well-known/oauth-protected-resource": { "get": { "summary": "RFC 9728", "responses": { "200": { "description": "metadata" } } } },
        "/.well-known/oauth-authorization-server": { "get": { "summary": "RFC 8414", "responses": { "200": { "description": "metadata" } } } },
        "/oauth/register": { "post": { "summary": "Dynamic client registration", "responses": { "201": { "description": "client" } } } },
        "/oauth/authorize": { "get": { "summary": "Authorize redirect", "responses": { "302": { "description": "consent" } } } },
        "/oauth/authorize/decision": { "post": { "summary": "Consent decision", "responses": { "302": { "description": "code" } } } },
        "/oauth/token": { "post": { "summary": "Token", "responses": { "200": { "description": "tokens" } } } },
        "/api/v2/auth/oauth-grants": { "get": { "summary": "Connected apps", "responses": { "200": { "description": "list" } } } },
        "/api/v2/auth/oauth-grants/{id}": { "delete": { "summary": "Revoke grant", "responses": { "204": { "description": "ok" } } } },
        "/api/v2/branding": { "get": { "summary": "Public branding", "responses": { "200": { "description": "identity" } } } },
        "/api/v2/branding/logo": { "get": { "summary": "Instance logo", "responses": { "200": { "description": "bytes" }, "404": { "description": "missing" } } } },
        "/api/v2/auth/oidc/config": { "get": { "summary": "OIDC discovery for SPA", "responses": { "200": { "description": "enabled flag" } } } },
        "/api/v2/auth/oidc/start": { "get": { "summary": "Start OIDC login", "responses": { "302": { "description": "IdP" } } } },
        "/api/v2/auth/oidc/callback": { "get": { "summary": "OIDC callback", "responses": { "302": { "description": "session" } } } },
        "/api/v2/knowledge/search": { "post": { "summary": "Search knowledge", "responses": { "200": { "description": "hits" } } } },
        "/api/v2/knowledge/documents/upload": { "post": { "summary": "Upload document", "responses": { "201": { "description": "pending" } } } },
        "/api/v2/knowledge/documents/{id}/file": { "get": { "summary": "Download original file", "responses": { "200": { "description": "bytes" } } } },
        "/api/v2/knowledge/documents/{id}/reindex": { "post": { "summary": "Reindex document", "responses": { "202": { "description": "queued" } } } },
        "/api/v2/auth/login": { "post": { "summary": "Login", "responses": { "200": { "description": "cookies" } } } },
        "/api/v2/auth/logout": { "post": { "summary": "Logout", "responses": { "204": { "description": "cleared" } } } },
        "/api/v2/auth/refresh": { "post": { "summary": "Refresh", "responses": { "204": { "description": "rotated" } } } },
        "/api/v2/auth/me": {
            "get": { "summary": "Current user", "responses": { "200": { "description": "me" } } },
            "patch": { "summary": "Update language or timezone", "responses": { "200": { "description": "me" } } }
        },
        "/api/v2/auth/password": { "post": { "summary": "Change password", "responses": { "204": { "description": "ok" } } } },
        "/api/v2/auth/totp/enroll": { "post": { "summary": "TOTP enroll", "responses": { "200": { "description": "secret" } } } },
        "/api/v2/auth/totp/confirm": { "post": { "summary": "TOTP confirm", "responses": { "204": { "description": "ok" } } } },
        "/api/v2/auth/totp/disable": { "post": { "summary": "TOTP disable", "responses": { "204": { "description": "ok" } } } },
        "/api/v2/auth/tokens": {
            "get": { "summary": "List PATs", "responses": { "200": { "description": "list" } } },
            "post": { "summary": "Create PAT", "responses": { "201": { "description": "token once" } } }
        },
        "/api/v2/auth/tokens/{id}": { "delete": { "summary": "Revoke PAT", "responses": { "204": { "description": "ok" } } } },
        "/api/v2/admin/users": {
            "get": { "summary": "List users", "responses": { "200": { "description": "list" } } },
            "post": { "summary": "Create user", "responses": { "201": { "description": "created" } } }
        },
        "/api/v2/admin/users/{id}": {
            "get": { "summary": "Get user", "responses": { "200": { "description": "user" } } },
            "patch": { "summary": "Patch user", "responses": { "200": { "description": "user" } } }
        },
        "/api/v2/admin/users/{id}/roles": { "put": { "summary": "Replace roles", "responses": { "200": { "description": "ok" } } } },
        "/api/v2/admin/roles": { "get": { "summary": "List roles", "responses": { "200": { "description": "roles" } } } },
        "/api/v2/admin/audit": { "get": { "summary": "Audit log", "responses": { "200": { "description": "list" } } } },
        "/api/v2/admin/settings": { "get": { "summary": "Settings", "responses": { "200": { "description": "map" } } } },
        "/api/v2/admin/settings/{key}": { "put": { "summary": "Put setting", "responses": { "200": { "description": "ok" } } } },
        "/api/v2/admin/connectors": {
            "get": { "summary": "List connectors", "responses": { "200": { "description": "list" } } },
            "post": { "summary": "Create connector", "responses": { "201": { "description": "created" } } }
        },
        "/api/v2/admin/connectors/{id}": {
            "get": { "summary": "Get connector", "responses": { "200": { "description": "row" } } },
            "patch": { "summary": "Patch connector", "responses": { "200": { "description": "row" } } },
            "delete": { "summary": "Delete connector", "responses": { "204": { "description": "ok" } } }
        },
        "/api/v2/admin/connectors/{id}/test": { "post": { "summary": "Test connector", "responses": { "200": { "description": "health" } } } },
        "/api/v2/admin/connectors/{id}/sync": { "post": { "summary": "Sync now", "responses": { "200": { "description": "counts" } } } },
        "/api/v2/schema/objects": { "get": { "summary": "Readable objects", "responses": { "200": { "description": "schema" } } } },
        "/api/v2/realtime/sse": { "get": { "summary": "Realtime SSE", "responses": { "200": { "description": "event-stream" } } } },
        "/api/v2/actions": { "get": { "summary": "Invocable actions", "responses": { "200": { "description": "list" } } } },
        "/api/v2/action-runs": { "get": { "summary": "Action runs", "responses": { "200": { "description": "list" } } } },
        "/api/v2/action-runs/{id}": { "get": { "summary": "Action run", "responses": { "200": { "description": "run" } } } },
    })
}

/// OpenAPI 3.1 document; `info.title` is the instance name.
pub async fn openapi_json(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let mut paths = static_paths();
    let Some(paths_obj) = paths.as_object_mut() else {
        return Err(ApiError::Internal("openapi paths".into()));
    };
    let mut schemas = serde_json::Map::new();
    for m in state.registry.modules.values() {
        for model in &m.models {
            let name = format!("{}_{}", m.name, model.object);
            schemas.insert(name.clone(), object_schema(model));
            let base = format!("/api/v2/objects/{}/{}", m.name, model.object);
            let ref_s = format!("#/components/schemas/{name}");
            paths_obj.insert(
                base.clone(),
                json!({
                    "get": {
                        "summary": format!("List {}", model.label),
                        "operationId": format!("list_{name}"),
                        "responses": { "200": { "description": "list" } }
                    },
                    "post": {
                        "summary": format!("Create {}", model.label),
                        "operationId": format!("create_{name}"),
                        "requestBody": {
                            "required": true,
                            "content": { "application/json": { "schema": { "$ref": ref_s } } }
                        },
                        "responses": { "201": { "description": "created" } }
                    }
                }),
            );
            paths_obj.insert(
                format!("{base}/{{id}}"),
                json!({
                    "get": {
                        "summary": format!("Get {}", model.label),
                        "operationId": format!("get_{name}"),
                        "responses": { "200": { "description": "record" }, "404": { "description": "missing" } }
                    },
                    "patch": {
                        "summary": format!("Update {}", model.label),
                        "operationId": format!("patch_{name}"),
                        "requestBody": {
                            "content": { "application/json": { "schema": { "$ref": ref_s } } }
                        },
                        "responses": { "200": { "description": "updated" } }
                    },
                    "delete": {
                        "summary": format!("Soft-delete {}", model.label),
                        "operationId": format!("delete_{name}"),
                        "responses": { "204": { "description": "deleted" } }
                    }
                }),
            );
        }
        for a in &m.actions.action {
            paths_obj.insert(
                format!("/api/v2/actions/{}", a.id),
                json!({
                    "post": {
                        "summary": a.title,
                        "operationId": a.id.replace('.', "_"),
                        "description": a.description,
                        "x-orbiteus-action": true,
                        "responses": { "200": { "description": "result" } }
                    }
                }),
            );
        }
    }
    let built = OpenApiBuilder::new()
        .info(
            InfoBuilder::new()
                .title(&state.cfg.identity.name)
                .version(env!("CARGO_PKG_VERSION"))
                .build(),
        )
        .build();
    let mut doc = serde_json::to_value(built).map_err(|e| ApiError::Internal(e.to_string()))?;
    doc["openapi"] = json!("3.1.0");
    doc["paths"] = paths;
    doc["components"] = json!({ "schemas": schemas });
    Ok(Json(doc))
}
