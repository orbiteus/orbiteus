//! `/api/v2/openapi.json` — OpenAPI 3.1, static kernel + dynamic objects/actions.

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use serde_json::{Value, json};

use crate::auth::ratelimit::{client_ip_from_headers, hit};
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
        "/api/v2/auth/login": { "post": { "summary": "Login", "responses": { "200": { "description": "cookies" } } } },
        "/api/v2/auth/logout": { "post": { "summary": "Logout", "responses": { "204": { "description": "cleared" } } } },
        "/api/v2/auth/refresh": { "post": { "summary": "Refresh", "responses": { "204": { "description": "rotated" } } } },
        "/api/v2/auth/me": { "get": { "summary": "Current user", "responses": { "200": { "description": "me" } } } },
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
        "/api/v2/admin/settings": { "get": { "summary": "Settings", "responses": { "200": { "description": "map" } } } },
        "/api/v2/admin/settings/{key}": { "put": { "summary": "Put setting", "responses": { "200": { "description": "ok" } } } },
        "/api/v2/schema/objects": { "get": { "summary": "Readable objects", "responses": { "200": { "description": "schema" } } } },
        "/api/v2/actions": { "get": { "summary": "Invocable actions", "responses": { "200": { "description": "list" } } } },
        "/api/v2/action-runs": { "get": { "summary": "Action runs", "responses": { "200": { "description": "list" } } } },
        "/api/v2/action-runs/{id}": { "get": { "summary": "Action run", "responses": { "200": { "description": "run" } } } },
    })
}

/// OpenAPI 3.1 document; `info.title` is the instance name.
pub async fn openapi_json(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    let ip = client_ip_from_headers(
        &headers,
        &axum::http::Extensions::new(),
        &state.cfg.trusted_proxies,
    );
    hit(&state, "ip", &ip, 120, 60).await?;
    let mut paths = static_paths();
    let paths_obj = paths.as_object_mut().expect("object");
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
                        "responses": { "200": { "description": "result" } }
                    }
                }),
            );
        }
    }
    Ok(Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": state.cfg.identity.name,
            "version": env!("CARGO_PKG_VERSION"),
        },
        "paths": paths,
        "components": { "schemas": schemas }
    })))
}
