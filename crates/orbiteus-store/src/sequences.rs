//! Document number sequences (F4).

use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{PgTransaction, StoreError};

/// Allocate the next formatted value inside `tx`.
pub async fn next_formatted(
    tx: &mut PgTransaction<'_>,
    tenant_id: Uuid,
    object: &str,
    field: &str,
    pattern: &str,
    now: OffsetDateTime,
) -> Result<String, StoreError> {
    let period = period_key(pattern, now);
    let n = next_raw(tx, tenant_id, object, field, &period).await?;
    Ok(render(pattern, now, n))
}

async fn next_raw(
    tx: &mut PgTransaction<'_>,
    tenant_id: Uuid,
    object: &str,
    field: &str,
    period_key: &str,
) -> Result<i64, StoreError> {
    let row: (i64,) = sqlx::query_as(
        r#"
        INSERT INTO kernel_sequences (tenant_id, object, field, period_key, next_value)
        VALUES ($1, $2, $3, $4, 2)
        ON CONFLICT (tenant_id, object, field, period_key)
        DO UPDATE SET next_value = kernel_sequences.next_value + 1
        RETURNING next_value - 1
        "#,
    )
    .bind(tenant_id)
    .bind(object)
    .bind(field)
    .bind(period_key)
    .fetch_one(&mut **tx)
    .await?;
    Ok(row.0)
}

fn period_key(pattern: &str, now: OffsetDateTime) -> String {
    let y = now.year();
    let m = u8::from(now.month());
    if pattern.contains("{MM}") {
        format!("{y:04}-{m:02}")
    } else if pattern.contains("{YYYY}") || pattern.contains("{YY}") {
        format!("{y:04}")
    } else {
        String::new()
    }
}

fn render(pattern: &str, now: OffsetDateTime, n: i64) -> String {
    let y = now.year();
    let m = u8::from(now.month());
    let mut out = pattern
        .replace("{YYYY}", &format!("{y:04}"))
        .replace("{YY}", &format!("{:02}", y % 100))
        .replace("{MM}", &format!("{m:02}"));
    if let Some(start) = out.find("{seq:")
        && let Some(end) = out[start..].find('}')
    {
        let token = &out[start..start + end + 1];
        let width: usize = token
            .trim_start_matches("{seq:")
            .trim_end_matches('}')
            .parse()
            .unwrap_or(1)
            .clamp(1, 12);
        let num = format!("{n:0width$}");
        out = out.replace(token, &num);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::Month;

    #[test]
    fn renders_tokens() {
        let now = OffsetDateTime::now_utc()
            .replace_year(2026)
            .unwrap()
            .replace_month(Month::March)
            .unwrap();
        assert_eq!(render("LEAD-{YYYY}-{seq:6}", now, 123), "LEAD-2026-000123");
        assert_eq!(period_key("LEAD-{YYYY}-{seq:6}", now), "2026");
        assert_eq!(period_key("X-{MM}", now), "2026-03");
        assert_eq!(period_key("plain-{seq:2}", now), "");
    }
}
