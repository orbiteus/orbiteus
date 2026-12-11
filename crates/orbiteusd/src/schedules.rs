//! 30s scheduler tick (F6). Five-field cron; Redis slot lock.

use redis::aio::ConnectionManager;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::worker::ConnectorRuntime;

/// Fire due schedules for every tenant.
pub async fn tick(pool: &PgPool, redis: &mut ConnectionManager, rt: &ConnectorRuntime) {
    let tenants: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM kernel_tenants WHERE active")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let now = OffsetDateTime::now_utc();
    for tenant_id in tenants {
        for spec in collect_specs(rt) {
            if let Err(e) = tick_one(pool, redis, tenant_id, &spec, now).await {
                tracing::warn!(error = %e, schedule = %spec.id, "schedule tick");
            }
        }
        if let Err(e) = tick_agents(pool, redis, tenant_id, now).await {
            tracing::warn!(error = %e, %tenant_id, "agent schedule tick");
        }
    }
}

/// Enqueue due `kernel_agents.schedule_cron` runs.
pub async fn tick_agents(
    pool: &PgPool,
    redis: &mut ConnectionManager,
    tenant_id: Uuid,
    now: OffsetDateTime,
) -> Result<(), String> {
    let rows = sqlx::query(
        r#"
        SELECT id, code, schedule_cron, schedule_prompt, run_as_user_id
        FROM kernel_agents
        WHERE tenant_id = $1 AND active AND schedule_cron IS NOT NULL AND run_as_user_id IS NOT NULL
        "#,
    )
    .bind(tenant_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    for row in rows {
        use sqlx::Row;
        let cron: String = row.try_get("schedule_cron").unwrap_or_default();
        let next = next_after(&cron, now - time::Duration::minutes(1)).unwrap_or(now);
        if next > now {
            continue;
        }
        let code: String = row.try_get("code").unwrap_or_default();
        let key = format!("orb:lock:agent-sched:{tenant_id}:{code}");
        let got: Option<String> = redis::cmd("SET")
            .arg(&key)
            .arg("1")
            .arg("NX")
            .arg("EX")
            .arg(120)
            .query_async(redis)
            .await
            .map_err(|e| e.to_string())?;
        if got.as_deref() != Some("OK") {
            continue;
        }
        let agent_id: Uuid = row.try_get("id").map_err(|e| e.to_string())?;
        let user_id: Uuid = row.try_get("run_as_user_id").map_err(|e| e.to_string())?;
        let prompt: String = row
            .try_get::<Option<String>, _>("schedule_prompt")
            .ok()
            .flatten()
            .unwrap_or_else(|| format!("Scheduled run for {code}"));
        let rid = orbiteus_core::new_id();
        sqlx::query(
            r#"
            INSERT INTO kernel_agent_runs
              (id, tenant_id, agent_id, user_id, trigger, status, prompt, messages)
            VALUES ($1,$2,$3,$4,'schedule','queued',$5,'[]'::jsonb)
            "#,
        )
        .bind(rid)
        .bind(tenant_id)
        .bind(agent_id)
        .bind(user_id)
        .bind(&prompt)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
        let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
        orbiteus_store::enqueue(
            &mut tx,
            tenant_id,
            "agent.run",
            json!({ "run_id": rid }),
            None,
        )
        .await
        .map_err(|e| e.to_string())?;
        tx.commit().await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

struct Spec {
    id: String,
    action: String,
    cron: String,
    enabled: bool,
    input: Value,
}

fn collect_specs(rt: &ConnectorRuntime) -> Vec<Spec> {
    let mut out = Vec::new();
    for m in rt.modules.modules.values() {
        for s in &m.actions.schedule {
            let Some(id) = s.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            out.push(Spec {
                id: id.to_string(),
                action: s
                    .get("action")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                cron: s
                    .get("cron")
                    .and_then(|v| v.as_str())
                    .unwrap_or("0 * * * *")
                    .to_string(),
                enabled: s.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
                input: s
                    .get("input")
                    .and_then(|v| serde_json::to_value(v).ok())
                    .unwrap_or(json!({})),
            });
        }
    }
    out
}

async fn tick_one(
    pool: &PgPool,
    redis: &mut ConnectionManager,
    tenant_id: Uuid,
    spec: &Spec,
    now: OffsetDateTime,
) -> Result<(), String> {
    let row = sqlx::query(
        "SELECT enabled, cron, next_run_at FROM kernel_schedules WHERE tenant_id = $1 AND schedule_id = $2",
    )
    .bind(tenant_id)
    .bind(&spec.id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?;
    let (enabled, cron) = if let Some(r) = row {
        use sqlx::Row;
        let en: bool = r.try_get("enabled").unwrap_or(spec.enabled);
        let c: String = r
            .try_get::<Option<String>, _>("cron")
            .ok()
            .flatten()
            .unwrap_or_else(|| spec.cron.clone());
        (en, c)
    } else {
        (spec.enabled, spec.cron.clone())
    };
    if !enabled {
        return Ok(());
    }
    let next = next_after(&cron, now - time::Duration::minutes(1)).unwrap_or(now);
    if next > now {
        return Ok(());
    }
    let key = format!("orb:lock:sched:{tenant_id}:{}", spec.id);
    let got: Option<String> = redis::cmd("SET")
        .arg(&key)
        .arg("1")
        .arg("NX")
        .arg("EX")
        .arg(120)
        .query_async(redis)
        .await
        .map_err(|e| e.to_string())?;
    if got.as_deref() != Some("OK") {
        return Ok(());
    }
    enqueue_run(
        pool,
        tenant_id,
        &spec.id,
        &spec.action,
        expand_schedule_vars(spec.input.clone()),
    )
    .await?;
    let nxt = next_after(&cron, now).unwrap_or(now + time::Duration::hours(1));
    sqlx::query(
        r#"
        INSERT INTO kernel_schedules (tenant_id, schedule_id, enabled, cron, last_run_at, next_run_at, last_status)
        VALUES ($1,$2,true,$3,now(),$4,'queued')
        ON CONFLICT (tenant_id, schedule_id) DO UPDATE SET
          last_run_at = now(), next_run_at = $4, last_status = 'queued'
        "#,
    )
    .bind(tenant_id)
    .bind(&spec.id)
    .bind(&cron)
    .bind(nxt)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) fn expand_schedule_vars(v: Value) -> Value {
    let today = OffsetDateTime::now_utc().date();
    let yesterday = today - time::Duration::days(1);
    let now = OffsetDateTime::now_utc();
    fn walk(v: Value, today: time::Date, yesterday: time::Date, now: OffsetDateTime) -> Value {
        match v {
            Value::String(s) => Value::String(match s.as_str() {
                "$today" => today.to_string(),
                "$yesterday" => yesterday.to_string(),
                "$now" => now
                    .format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_else(|_| now.to_string()),
                _ => s,
            }),
            Value::Array(xs) => Value::Array(
                xs.into_iter()
                    .map(|x| walk(x, today, yesterday, now))
                    .collect(),
            ),
            Value::Object(map) => Value::Object(
                map.into_iter()
                    .map(|(k, x)| (k, walk(x, today, yesterday, now)))
                    .collect(),
            ),
            other => other,
        }
    }
    walk(v, today, yesterday, now)
}

/// Enqueue `schedule.run` for the worker.
pub async fn enqueue_run(
    pool: &PgPool,
    tenant_id: Uuid,
    schedule_id: &str,
    action: &str,
    input: Value,
) -> Result<Uuid, String> {
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    let id = orbiteus_store::enqueue(
        &mut tx,
        tenant_id,
        "schedule.run",
        json!({ "schedule_id": schedule_id, "action": action, "input": input }),
        None,
    )
    .await
    .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(id)
}

/// Next fire strictly after `from` (minute resolution).
pub fn next_after(expr: &str, from: OffsetDateTime) -> Option<OffsetDateTime> {
    let parts: Vec<&str> = expr.split_whitespace().collect();
    if parts.len() != 5 {
        return None;
    }
    let mut t =
        from.replace_second(0).ok()?.replace_nanosecond(0).ok()? + time::Duration::minutes(1);
    for _ in 0..(366 * 24 * 60) {
        if field_ok(parts[0], t.minute())
            && field_ok(parts[1], t.hour())
            && field_ok(parts[2], t.day())
            && field_ok(parts[3], u8::from(t.month()))
            && field_ok(parts[4], t.weekday().number_days_from_sunday())
        {
            return Some(t);
        }
        t += time::Duration::minutes(1);
    }
    None
}

fn field_ok(field: &str, value: u8) -> bool {
    if field == "*" {
        return true;
    }
    if let Some(rest) = field.strip_prefix("*/")
        && let Ok(n) = rest.parse::<u8>()
    {
        return n != 0 && value.is_multiple_of(n);
    }
    field.split(',').any(|p| {
        if let Some((a, b)) = p.split_once('-') {
            let Ok(lo) = a.parse::<u8>() else {
                return false;
            };
            let Ok(hi) = b.parse::<u8>() else {
                return false;
            };
            return value >= lo && value <= hi;
        }
        p.parse::<u8>().ok() == Some(value)
    })
}

#[cfg(test)]
mod tests {
    use super::next_after;
    use time::{Duration, OffsetDateTime};

    #[test]
    fn hourly_advances() {
        let t = OffsetDateTime::UNIX_EPOCH + Duration::days(20_000);
        let aligned = t
            .replace_minute(0)
            .and_then(|x| x.replace_second(0))
            .expect("t");
        let n = next_after("0 * * * *", aligned).expect("n");
        assert_eq!(n.minute(), 0);
    }

    #[test]
    fn weekday_range_mon_fri() {
        assert!(super::field_ok("1-5", 1));
        assert!(super::field_ok("1-5", 5));
        assert!(!super::field_ok("1-5", 0));
        assert!(!super::field_ok("1-5", 6));
        let t = OffsetDateTime::UNIX_EPOCH + Duration::days(20_000);
        let n = next_after("0 7 * * 1-5", t).expect("n");
        assert_eq!(n.hour(), 7);
        assert_eq!(n.minute(), 0);
        let wd = n.weekday().number_days_from_sunday();
        assert!((1..=5).contains(&wd), "weekday {wd}");
    }
}
