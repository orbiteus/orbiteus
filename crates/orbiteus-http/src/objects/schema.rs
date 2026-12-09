//! `GET /api/v2/schema/objects`.

use axum::Json;
use axum::extract::State;
use serde::Serialize;
use serde_json::Value;

use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;
use orbiteus_rbac::Op;

#[derive(Serialize)]
pub struct SchemaResponse {
    items: Vec<SchemaObject>,
}

#[derive(Serialize)]
pub(crate) struct SchemaObject {
    pub(crate) id: String,
    label: String,
    description: String,
    title_field: String,
    ops: Vec<&'static str>,
    fields: Vec<Value>,
}

/// Objects the principal can read, plus ops they can actually do.
#[utoipa::path(get, path = "/api/v2/schema/objects", operation_id = "get_api_v2_schema_objects", tag = "objects", summary = "Readable objects", responses((status = 200, description = "ok")))]
pub async fn schema_objects(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<SchemaResponse>, ApiError> {
    let roles = state
        .role_cache
        .get(user.principal.tenant_id, user.principal.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(SchemaResponse {
        items: readable_objects(&state, &user.principal, &roles, false),
    }))
}

/// Schema rows the principal can `read`. `ai_only` skips `ai_visible = false`.
pub(crate) fn readable_objects(
    state: &AppState,
    principal: &orbiteus_core::Principal,
    roles: &[String],
    ai_only: bool,
) -> Vec<SchemaObject> {
    let mut items = Vec::new();
    for m in state.registry.modules.values() {
        for model in &m.models {
            if ai_only && !model.ai_visible {
                continue;
            }
            let object = format!("{}.{}", m.name, model.object);
            if !state.policies.can(principal, roles, &object, Op::Read) {
                continue;
            }
            let ops: Vec<&'static str> = Op::all()
                .into_iter()
                .filter(|op| state.policies.can(principal, roles, &object, *op))
                .map(Op::as_str)
                .collect();
            let fields = model
                .field
                .iter()
                .map(|f| {
                    let mut o = serde_json::json!({
                        "name": f.name,
                        "type": format!("{:?}", f.ty).to_ascii_lowercase(),
                        "label": f.label,
                        "required": f.required,
                        "readonly": f.readonly,
                        "searchable": f.searchable,
                    });
                    if let Some(max) = f.max_length {
                        o["max_length"] = max.into();
                    }
                    if let Some(vals) = &f.values {
                        o["values"] =
                            Value::Array(vals.iter().cloned().map(Value::String).collect());
                    }
                    if let Some(r) = &f.ref_target {
                        o["ref"] = Value::String(r.clone());
                    }
                    o
                })
                .collect();
            items.push(SchemaObject {
                id: object,
                label: model.label.clone(),
                description: model.description.clone(),
                title_field: model.title_field.clone(),
                ops,
                fields,
            });
        }
    }
    items.sort_by(|a, b| a.id.cmp(&b.id));
    items
}
