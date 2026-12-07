//! `builtin:mail_send` → outbox `mail.send`.

use orbiteus_core::FieldError;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

use crate::builtin::Ctx;
use crate::error::ActionError;
use orbiteus_store::PgTransaction;

fn emails_from(v: &Value) -> Result<Vec<String>, ActionError> {
    let arr = match v {
        Value::Array(a) => a.clone(),
        Value::String(s) => vec![Value::String(s.clone())],
        _ => {
            return Err(ActionError::Validation(vec![FieldError {
                pointer: "/to".into(),
                message: "must be an array of emails".into(),
            }]));
        }
    };
    let mut out = Vec::new();
    for item in arr {
        let Some(s) = item.as_str() else {
            return Err(ActionError::Validation(vec![FieldError {
                pointer: "/to".into(),
                message: "must be an array of emails".into(),
            }]));
        };
        let s = s.trim();
        if !s.contains('@') {
            return Err(ActionError::Validation(vec![FieldError {
                pointer: "/to".into(),
                message: "invalid email".into(),
            }]));
        }
        out.push(s.to_string());
    }
    if out.is_empty() {
        return Err(ActionError::Validation(vec![FieldError {
            pointer: "/to".into(),
            message: "at least one recipient".into(),
        }]));
    }
    if out.len() > 50 {
        return Err(ActionError::Validation(vec![FieldError {
            pointer: "/to".into(),
            message: "max 50 recipients".into(),
        }]));
    }
    Ok(out)
}

fn recipients(params: &Value, input: &Value) -> Result<Vec<String>, ActionError> {
    if let Some(v) = params.get("to")
        && !v.is_null()
    {
        return emails_from(v);
    }
    if let Some(v) = input.get("to")
        && !v.is_null()
    {
        return emails_from(v);
    }
    Err(ActionError::Validation(vec![FieldError {
        pointer: "/to".into(),
        message: "required (params.to or input.to)".into(),
    }]))
}

fn json_plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// `{{input.*}}` and `{{user.name}}` / `{{user.email}}` as plain text.
pub fn render_template(tpl: &str, input: &Value, user_name: &str, user_email: &str) -> String {
    let mut out = tpl
        .replace("{{user.name}}", user_name)
        .replace("{{user.email}}", user_email);
    if let Some(map) = input.as_object() {
        for (k, v) in map {
            let needle = format!("{{{{input.{k}}}}}");
            out = out.replace(&needle, &json_plain(v));
        }
    }
    out
}

async fn user_identity(
    pool: &sqlx::PgPool,
    user_id: Uuid,
) -> Result<(String, String), ActionError> {
    let row = sqlx::query("SELECT name, email FROM kernel_users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| ActionError::Internal(e.to_string()))?;
    match row {
        Some(r) => Ok((
            r.try_get("name")
                .map_err(|e| ActionError::Internal(e.to_string()))?,
            r.try_get("email")
                .map_err(|e| ActionError::Internal(e.to_string()))?,
        )),
        None => Ok((String::new(), String::new())),
    }
}

async fn reply_to(pool: &sqlx::PgPool, tenant_id: Uuid) -> Result<Option<String>, ActionError> {
    let value: Option<Value> = sqlx::query_scalar(
        "SELECT value FROM kernel_settings WHERE tenant_id = $1 AND key = 'mail.reply_to'",
    )
    .bind(tenant_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| ActionError::Internal(e.to_string()))?;
    Ok(value.and_then(|v| v.as_str().map(str::to_string)))
}

/// Enqueue one `mail.send` row; run stays `queued` until drain finishes.
pub async fn send(
    tx: &mut PgTransaction<'_>,
    ctx: &Ctx<'_>,
    params: &Value,
    input: &Value,
    action_run_id: Uuid,
) -> Result<Value, ActionError> {
    let to = recipients(params, input)?;
    let (name, email) = user_identity(ctx.pool, ctx.principal.user_id).await?;
    let subject = render_template(
        params["subject_template"].as_str().unwrap_or(""),
        input,
        &name,
        &email,
    );
    let text = render_template(
        params["text_template"].as_str().unwrap_or(""),
        input,
        &name,
        &email,
    );
    let mut payload = json!({
        "to": to,
        "subject": subject,
        "text": text,
    });
    if let Some(html_tpl) = params["html_template"].as_str() {
        payload["html"] = json!(render_template(html_tpl, input, &name, &email));
    }
    if let Some(rt) = reply_to(ctx.pool, ctx.principal.tenant_id).await? {
        payload["reply_to"] = json!(rt);
    }
    let n = to.len();
    orbiteus_store::enqueue(
        tx,
        ctx.principal.tenant_id,
        "mail.send",
        payload,
        Some(action_run_id),
    )
    .await
    .map_err(|e| ActionError::Internal(e.to_string()))?;
    Ok(json!({ "queued": true, "recipients": n }))
}

#[cfg(test)]
mod tests {
    use super::render_template;
    use serde_json::json;

    #[test]
    fn templates_plain() {
        let s = render_template(
            "Hi {{user.name}} #{{input.number}} {{user.email}}",
            &json!({"number": "A-1"}),
            "Ada",
            "ada@acme.test",
        );
        assert_eq!(s, "Hi Ada #A-1 ada@acme.test");
    }
}
