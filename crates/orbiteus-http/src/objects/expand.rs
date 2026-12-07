//! `?expand=` reference titles (F2).

use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use orbiteus_modules::{FieldType, ObjectModel, table_name};
use orbiteus_rbac::Op;
use orbiteus_store::objects as obj;

use super::scope::to_sql;
use crate::auth::extract::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

/// Apply up to 5 expand fields onto JSON records.
pub async fn apply(
    state: &AppState,
    user: &AuthUser,
    roles: &[String],
    model: &ObjectModel,
    items: &mut [Value],
    expand: &[String],
) -> Result<(), ApiError> {
    if expand.len() > 5 {
        return Err(ApiError::Query("expand allows at most 5 fields".into()));
    }
    for name in expand {
        let Some(field) = model.field.iter().find(|f| f.name == *name) else {
            return Err(ApiError::Query(format!("unknown expand field `{name}`")));
        };
        if field.ty != FieldType::Ref {
            return Err(ApiError::Query(format!("`{name}` is not a ref")));
        }
        let target = field
            .ref_target
            .as_deref()
            .ok_or_else(|| ApiError::Query(format!("`{name}` missing ref")))?;
        let mut ids: Vec<Uuid> = items
            .iter()
            .filter_map(|item| {
                item.get(name)
                    .and_then(Value::as_str)
                    .and_then(|s| Uuid::parse_str(s).ok())
            })
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let titles = load_titles(state, user, roles, target, &ids).await?;
        let key = format!("{name}__title");
        for item in items.iter_mut() {
            let title = item
                .get(name)
                .and_then(Value::as_str)
                .and_then(|s| Uuid::parse_str(s).ok())
                .and_then(|id| titles.get(&id).cloned())
                .flatten();
            if let Some(obj) = item.as_object_mut() {
                obj.insert(key.clone(), json!(title));
            }
        }
    }
    Ok(())
}

async fn load_titles(
    state: &AppState,
    user: &AuthUser,
    roles: &[String],
    target: &str,
    ids: &[Uuid],
) -> Result<std::collections::HashMap<Uuid, Option<String>>, ApiError> {
    let mut map = std::collections::HashMap::new();
    if ids.is_empty() {
        return Ok(map);
    }
    if target == "kernel.user" {
        let rows = sqlx::query(
            "SELECT id, name FROM kernel_users WHERE tenant_id = $1 AND id = ANY($2)",
        )
        .bind(user.principal.tenant_id)
        .bind(ids)
        .fetch_all(&state.sqlx)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
        for row in rows {
            let id: Uuid = row.try_get("id").map_err(|e| ApiError::Internal(e.to_string()))?;
            let name: String = row
                .try_get("name")
                .map_err(|e| ApiError::Internal(e.to_string()))?;
            map.insert(id, Some(name));
        }
        return Ok(map);
    }
    let Some((module, object)) = target.split_once('.') else {
        return Ok(map);
    };
    let Some((_, model)) = state.registry.object(module, object) else {
        return Ok(map);
    };
    let table = table_name(module, object);
    let key = format!("{module}.{object}");
    let scope = to_sql(
        state
            .policies
            .scope(&user.principal, roles, &key, Op::Read),
        &user.principal,
        roles,
    );
    for id in ids {
        match obj::get(
            &state.sqlx,
            &table,
            user.principal.tenant_id,
            *id,
            &scope,
        )
        .await
        {
            Ok(Some(rec)) => {
                let title = rec
                    .get(&model.title_field)
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                map.insert(*id, title);
            }
            Ok(None) => {
                map.insert(*id, None);
            }
            Err(e) => return Err(ApiError::Internal(e.to_string())),
        }
    }
    Ok(map)
}
