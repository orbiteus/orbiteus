//! `/api/v2/openapi.json` plus Swagger/ReDoc HTML (1.x `/api/docs` analogue).

use std::sync::OnceLock;

use axum::Json;
use axum::extract::State;
use axum::response::Html;
use serde_json::{Value, json};
use utoipa::openapi::OpenApi;

use crate::error::ApiError;
use crate::state::AppState;

static KERNEL_SPEC: OnceLock<OpenApi> = OnceLock::new();

/// Store the utoipa document collected from `#[utoipa::path]` + `routes!()`.
pub(crate) fn install_kernel_spec(api: OpenApi) {
    let _ = KERNEL_SPEC.set(api);
}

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

/// OpenAPI 3.1 document; `info.title` is the instance name.
#[utoipa::path(get, path = "/api/v2/openapi.json", operation_id = "get_api_v2_openapi_json", tag = "system", summary = "OpenAPI document", responses((status = 200, description = "ok")))]
pub async fn openapi_json(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let api = KERNEL_SPEC
        .get()
        .cloned()
        .unwrap_or_else(|| utoipa::openapi::OpenApiBuilder::new().build());
    let mut doc = serde_json::to_value(&api).map_err(|e| ApiError::Internal(e.to_string()))?;
    doc["openapi"] = json!("3.1.0");
    doc["info"]["title"] = json!(state.cfg.identity.name);
    doc["info"]["version"] = json!(env!("CARGO_PKG_VERSION"));
    if !doc["paths"].is_object() {
        doc["paths"] = json!({});
    }
    if !doc["components"].is_object() {
        doc["components"] = json!({ "schemas": {} });
    }
    if !doc["components"]["schemas"].is_object() {
        doc["components"]["schemas"] = json!({});
    }
    let mut extra_paths = serde_json::Map::new();
    let mut extra_schemas = serde_json::Map::new();
    for m in state.registry.modules.values() {
        for model in &m.models {
            let name = format!("{}_{}", m.name, model.object);
            extra_schemas.insert(name.clone(), object_schema(model));
            let base = format!("/api/v2/objects/{}/{}", m.name, model.object);
            let ref_s = format!("#/components/schemas/{name}");
            extra_paths.insert(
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
            extra_paths.insert(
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
            extra_paths.insert(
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
    if let Some(paths_obj) = doc["paths"].as_object_mut() {
        paths_obj.extend(extra_paths);
    }
    if let Some(schemas) = doc["components"]["schemas"].as_object_mut() {
        schemas.extend(extra_schemas);
    }
    Ok(Json(doc))
}

fn html_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Swagger UI — 1.x `GET /api/docs`. Spec is same-origin `/api/v2/openapi.json`.
#[utoipa::path(get, path = "/api/v2/docs", operation_id = "get_api_v2_docs", tag = "system", summary = "Swagger UI", responses((status = 200, description = "ok")))]
pub async fn swagger_ui(State(state): State<AppState>) -> Html<String> {
    let title = html_esc(&state.cfg.identity.name);
    Html(format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <meta name="viewport" content="width=device-width, initial-scale=1"/>
  <title>{title} API</title>
  <link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5.17.14/swagger-ui.css"/>
  <style>body {{ margin: 0; }}</style>
</head>
<body>
  <div id="swagger-ui"></div>
  <script src="https://cdn.jsdelivr.net/npm/swagger-ui-dist@5.17.14/swagger-ui-bundle.js"></script>
  <script>
    window.onload = function () {{
      window.ui = SwaggerUIBundle({{
        url: "/api/v2/openapi.json",
        dom_id: "#swagger-ui",
        presets: [SwaggerUIBundle.presets.apis],
        layout: "BaseLayout",
        tryItOutEnabled: true,
        persistAuthorization: true
      }});
    }};
  </script>
</body>
</html>"##
    ))
}

/// ReDoc — 1.x `GET /api/redoc`.
#[utoipa::path(get, path = "/api/v2/redoc", operation_id = "get_api_v2_redoc", tag = "system", summary = "ReDoc", responses((status = 200, description = "ok")))]
pub async fn redoc_ui(State(state): State<AppState>) -> Html<String> {
    let title = html_esc(&state.cfg.identity.name);
    Html(format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8"/>
  <meta name="viewport" content="width=device-width, initial-scale=1"/>
  <title>{title} API</title>
  <style>body {{ margin: 0; padding: 0; }}</style>
</head>
<body>
  <div id="redoc"></div>
  <script src="https://cdn.jsdelivr.net/npm/redoc@2.2.0/bundles/redoc.standalone.js"></script>
  <script>
    Redoc.init("/api/v2/openapi.json", {{}}, document.getElementById("redoc"));
  </script>
</body>
</html>"#
    ))
}
