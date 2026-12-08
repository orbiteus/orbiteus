//! Dynamic object SQL. Identifiers are validated; never interpolated from
//! user strings that fail `ident_ok`.

use serde_json::Value;
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, QueryBuilder, Row};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::error::{PgTransaction, StoreError};

/// Postgres bind kind for a model field (never guessed from JSON).
#[derive(Debug, Clone, Copy)]
pub enum SqlType {
    /// `text`.
    Text,
    /// `bigint`.
    Int,
    /// `boolean`.
    Bool,
    /// `uuid`.
    Uuid,
    /// `timestamptz`.
    Ts,
    /// `date` (ISO text).
    Date,
    /// `numeric` as text.
    Numeric,
    /// `jsonb`.
    Json,
}

/// One column write.
#[derive(Debug, Clone)]
pub struct WriteCol {
    /// Validated identifier.
    pub name: String,
    /// Registry type.
    pub sql: SqlType,
    /// JSON value.
    pub value: Value,
}

/// Safe SQL identifier (`[a-z][a-z0-9_]*`).
pub fn ident_ok(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        }
        _ => false,
    }
}

fn quote(ident: &str) -> Result<String, StoreError> {
    if !ident_ok(ident) {
        return Err(StoreError::InvalidIdent);
    }
    Ok(format!("\"{ident}\""))
}

/// Comparison / membership operator on a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    /// `=`.
    Eq,
    /// `<>`.
    Ne,
    /// `>`.
    Gt,
    /// `>=`.
    Gte,
    /// `<`.
    Lt,
    /// `<=`.
    Lte,
    /// `ILIKE %v%`.
    Contains,
    /// `ILIKE v%`.
    StartsWith,
    /// `IN`.
    In,
    /// `IS NULL`.
    IsNull,
    /// `IS NOT NULL`.
    IsNotNull,
    /// jsonb `?|`.
    Overlaps,
}

/// Bound value.
#[derive(Debug, Clone)]
pub enum Cell {
    /// JSON null.
    Null,
    /// Boolean.
    Bool(bool),
    /// Integer.
    I64(i64),
    /// Text / decimal as text.
    Text(String),
    /// Postgres `date`.
    Date(Date),
    /// UUID.
    Uuid(Uuid),
    /// JSON.
    Json(Value),
    /// Text array.
    Texts(Vec<String>),
    /// Timestamptz.
    Ts(OffsetDateTime),
}

/// One AND clause.
#[derive(Debug, Clone)]
pub struct Clause {
    /// Validated column.
    pub column: String,
    /// Operator.
    pub op: Cmp,
    /// Bind (ignored for null checks).
    pub value: Cell,
}

/// OR of AND-groups. Empty inner vec is TRUE.
#[derive(Debug, Clone, Default)]
pub struct ScopeSql {
    /// `None` = unrestricted (no extra predicate).
    pub deny: bool,
    /// Restricted branches; empty = unrestricted.
    pub branches: Option<Vec<Vec<Clause>>>,
}

/// Sort column.
#[derive(Debug, Clone)]
pub struct SortSpec {
    /// Column.
    pub column: String,
    /// DESC.
    pub desc: bool,
}

/// List query.
pub struct ListQuery<'a> {
    /// `m_module_object`.
    pub table: &'a str,
    /// Tenant.
    pub tenant_id: Uuid,
    /// `Some(true)` default active; `Some(false)` inactive only.
    pub active: Option<bool>,
    /// User filters (AND).
    pub filters: Vec<Clause>,
    /// Search OR.
    pub q: Option<(Vec<String>, String)>,
    /// RBAC.
    pub scope: ScopeSql,
    /// Order.
    pub sort: Vec<SortSpec>,
    /// Page.
    pub limit: i64,
    /// Skip.
    pub offset: i64,
    /// Count mode.
    pub count: CountMode,
}

/// `count` query param.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountMode {
    /// Full `COUNT(*)`.
    Exact,
    /// Cap at 10_000.
    Capped,
    /// Skip.
    None,
}

/// List payload.
pub struct ListResult {
    /// Records without `tenant_id`, with `etag`.
    pub items: Vec<Value>,
    /// Total or capped or none.
    pub total: Option<i64>,
    /// `true` when capped and hit the ceiling.
    pub total_capped: bool,
}

fn push_cell(qb: &mut QueryBuilder<Postgres>, cell: &Cell) {
    match cell {
        Cell::Null => {
            qb.push("NULL");
        }
        Cell::Bool(v) => {
            qb.push_bind(*v);
        }
        Cell::I64(v) => {
            qb.push_bind(*v);
        }
        Cell::Text(v) => {
            qb.push_bind(v.clone());
        }
        Cell::Uuid(v) => {
            qb.push_bind(*v);
        }
        Cell::Json(v) => {
            qb.push_bind(v.clone());
        }
        Cell::Texts(v) => {
            qb.push_bind(v.clone());
        }
        Cell::Ts(v) => {
            qb.push_bind(*v);
        }
        Cell::Date(v) => {
            qb.push_bind(*v);
        }
    }
}

fn numeric_sql(s: &str) -> Result<&str, StoreError> {
    if s.is_empty() {
        return Err(StoreError::InvalidIdent);
    }
    let mut saw_digit = false;
    let mut saw_dot = false;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b'+' | b'-' if i == 0 => {}
            b'.' if !saw_dot => saw_dot = true,
            b'0'..=b'9' => saw_digit = true,
            _ => return Err(StoreError::InvalidIdent),
        }
    }
    if !saw_digit {
        return Err(StoreError::InvalidIdent);
    }
    Ok(s)
}

fn parse_iso_date(s: &str) -> Result<Date, StoreError> {
    let mut it = s.split('-');
    let y = it
        .next()
        .and_then(|p| p.parse::<i32>().ok())
        .ok_or(StoreError::InvalidIdent)?;
    let m = it
        .next()
        .and_then(|p| p.parse::<u8>().ok())
        .ok_or(StoreError::InvalidIdent)?;
    let d = it
        .next()
        .and_then(|p| p.parse::<u8>().ok())
        .ok_or(StoreError::InvalidIdent)?;
    if it.next().is_some() {
        return Err(StoreError::InvalidIdent);
    }
    let month = time::Month::try_from(m).map_err(|_| StoreError::InvalidIdent)?;
    Date::from_calendar_date(y, month, d).map_err(|_| StoreError::InvalidIdent)
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn push_clause(qb: &mut QueryBuilder<Postgres>, c: &Clause) -> Result<(), StoreError> {
    let col = quote(&c.column)?;
    match c.op {
        Cmp::IsNull => {
            qb.push(&col);
            qb.push(" IS NULL");
        }
        Cmp::IsNotNull => {
            qb.push(&col);
            qb.push(" IS NOT NULL");
        }
        Cmp::Contains => {
            let Cell::Text(s) = &c.value else {
                return Err(StoreError::InvalidIdent);
            };
            qb.push(&col);
            qb.push(" ILIKE ");
            qb.push_bind(format!("%{}%", escape_like(s)));
            qb.push(" ESCAPE '\\'");
        }
        Cmp::StartsWith => {
            let Cell::Text(s) = &c.value else {
                return Err(StoreError::InvalidIdent);
            };
            qb.push(&col);
            qb.push(" ILIKE ");
            qb.push_bind(format!("{}%", escape_like(s)));
            qb.push(" ESCAPE '\\'");
        }
        Cmp::In => {
            qb.push(&col);
            qb.push(" IN (");
            match &c.value {
                Cell::Texts(vals) => {
                    if vals.is_empty() {
                        qb.push("NULL");
                    } else {
                        let mut sep = qb.separated(",");
                        for v in vals {
                            sep.push_bind(v.clone());
                        }
                    }
                }
                Cell::Text(s) => {
                    qb.push_bind(s.clone());
                }
                other => {
                    push_cell(qb, other);
                }
            }
            qb.push(")");
        }
        Cmp::Overlaps => {
            qb.push("EXISTS (SELECT 1 FROM jsonb_array_elements_text((");
            qb.push(&col);
            qb.push(")::jsonb) AS _ov(v) WHERE _ov.v = ANY(");
            push_cell(qb, &c.value);
            qb.push("::text[]))");
        }
        Cmp::Eq | Cmp::Ne | Cmp::Gt | Cmp::Gte | Cmp::Lt | Cmp::Lte => {
            let op = match c.op {
                Cmp::Eq => " = ",
                Cmp::Ne => " <> ",
                Cmp::Gt => " > ",
                Cmp::Gte => " >= ",
                Cmp::Lt => " < ",
                Cmp::Lte => " <= ",
                _ => unreachable!(),
            };
            qb.push(&col);
            qb.push(op);
            push_cell(qb, &c.value);
        }
    }
    Ok(())
}

fn push_and(qb: &mut QueryBuilder<Postgres>, clauses: &[Clause]) -> Result<(), StoreError> {
    if clauses.is_empty() {
        qb.push("TRUE");
        return Ok(());
    }
    qb.push("(");
    for (i, c) in clauses.iter().enumerate() {
        if i > 0 {
            qb.push(" AND ");
        }
        push_clause(qb, c)?;
    }
    qb.push(")");
    Ok(())
}

/// Append `FROM … WHERE` (used by list and aggregate).
pub fn push_where(qb: &mut QueryBuilder<Postgres>, q: &ListQuery<'_>) -> Result<(), StoreError> {
    let table = quote(q.table)?;
    qb.push(" FROM ");
    qb.push(&table);
    qb.push(" t WHERE t.tenant_id = ");
    qb.push_bind(q.tenant_id);
    if let Some(active) = q.active {
        qb.push(" AND t.active = ");
        qb.push_bind(active);
    }
    for f in &q.filters {
        qb.push(" AND ");
        push_clause(qb, f)?;
    }
    if let Some((cols, needle)) = &q.q {
        qb.push(" AND (");
        for (i, col) in cols.iter().enumerate() {
            if i > 0 {
                qb.push(" OR ");
            }
            push_clause(
                qb,
                &Clause {
                    column: col.clone(),
                    op: Cmp::Contains,
                    value: Cell::Text(needle.clone()),
                },
            )?;
        }
        if cols.is_empty() {
            qb.push("FALSE");
        }
        qb.push(")");
    }
    if q.scope.deny {
        qb.push(" AND FALSE");
        return Ok(());
    }
    if let Some(branches) = &q.scope.branches {
        qb.push(" AND (");
        for (i, br) in branches.iter().enumerate() {
            if i > 0 {
                qb.push(" OR ");
            }
            push_and(qb, br)?;
        }
        if branches.is_empty() {
            qb.push("TRUE");
        }
        qb.push(")");
    }
    Ok(())
}

/// ETag from `updated_at` (microseconds since epoch, quoted).
pub fn etag_of(ts: OffsetDateTime) -> String {
    let us = ts.unix_timestamp_nanos() / 1_000;
    format!("\"{us}\"")
}

/// Parse `If-Match` / JSON etag into `updated_at`.
pub fn parse_etag(raw: &str) -> Option<OffsetDateTime> {
    let s = raw.trim().trim_matches('"');
    let us: i128 = s.parse().ok()?;
    OffsetDateTime::from_unix_timestamp_nanos(us.checked_mul(1_000)?).ok()
}

fn attach_etag(mut rec: Value, ts: OffsetDateTime) -> Value {
    if let Value::Object(map) = &mut rec {
        map.remove("tenant_id");
        map.insert("etag".into(), Value::String(etag_of(ts)));
    }
    rec
}

/// List rows.
pub async fn list(pool: &PgPool, q: ListQuery<'_>) -> Result<ListResult, StoreError> {
    let table = quote(q.table)?;
    let mut data_qb: QueryBuilder<Postgres> =
        QueryBuilder::new("SELECT to_jsonb(t) AS rec, t.updated_at");
    push_where(&mut data_qb, &q)?;
    if q.sort.is_empty() {
        if q.limit != 1 || q.offset != 0 {
            data_qb.push(" ORDER BY t.created_at DESC");
        }
    } else {
        data_qb.push(" ORDER BY ");
        for (i, s) in q.sort.iter().enumerate() {
            if i > 0 {
                data_qb.push(", ");
            }
            data_qb.push(&quote(&s.column)?);
            if s.desc {
                data_qb.push(" DESC");
            } else {
                data_qb.push(" ASC");
            }
        }
    }
    data_qb.push(" LIMIT ");
    data_qb.push_bind(q.limit);
    data_qb.push(" OFFSET ");
    data_qb.push_bind(q.offset);
    let rows: Vec<(Json<Value>, OffsetDateTime)> = data_qb.build_query_as().fetch_all(pool).await?;
    let mut items = Vec::with_capacity(rows.len());
    for (rec, ts) in rows {
        items.push(attach_etag(rec.0, ts));
    }

    let (total, total_capped) = match q.count {
        CountMode::None => (None, false),
        CountMode::Exact => {
            let mut cqb: QueryBuilder<Postgres> = QueryBuilder::new("SELECT count(*)::bigint AS n");
            push_where(&mut cqb, &q)?;
            let n: i64 = cqb.build_query_as::<(i64,)>().fetch_one(pool).await?.0;
            (Some(n), false)
        }
        CountMode::Capped => {
            let mut cqb: QueryBuilder<Postgres> =
                QueryBuilder::new("SELECT count(*)::bigint AS n FROM (SELECT 1");
            push_where(&mut cqb, &q)?;
            cqb.push(" LIMIT 10001) s");
            let n: i64 = cqb.build_query_as::<(i64,)>().fetch_one(pool).await?.0;
            let _ = table;
            if n > 10_000 {
                (Some(10_000), true)
            } else {
                (Some(n), false)
            }
        }
    };
    Ok(ListResult {
        items,
        total,
        total_capped,
    })
}

fn map_db(e: sqlx::Error) -> StoreError {
    if let sqlx::Error::Database(d) = &e
        && d.code().as_deref() == Some("23505")
    {
        return StoreError::Unique;
    }
    StoreError::Sqlx(e)
}

/// Fetch one row by primary key (tenant + scope). `None` if not visible.
pub async fn get(
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
    scope: &ScopeSql,
) -> Result<Option<Value>, StoreError> {
    let q = ListQuery {
        table,
        tenant_id,
        active: None,
        filters: vec![Clause {
            column: "id".into(),
            op: Cmp::Eq,
            value: Cell::Uuid(id),
        }],
        q: None,
        scope: scope.clone(),
        sort: vec![],
        limit: 1,
        offset: 0,
        count: CountMode::None,
    };
    let mut qb: QueryBuilder<Postgres> =
        QueryBuilder::new("SELECT to_jsonb(t) AS rec, t.updated_at");
    push_where(&mut qb, &q)?;
    qb.push(" LIMIT 1");
    let row: Option<(Json<Value>, OffsetDateTime)> =
        qb.build_query_as().fetch_optional(pool).await?;
    Ok(row.map(|(rec, ts)| attach_etag(rec.0, ts)))
}

/// Insert and return the row (caller's transaction).
pub async fn insert(
    tx: &mut PgTransaction<'_>,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
    user_id: Uuid,
    cols: &[WriteCol],
) -> Result<Value, StoreError> {
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("INSERT INTO ");
    qb.push(&table_q);
    qb.push(" (id, tenant_id, created_by, updated_by");
    for c in cols {
        qb.push(", ");
        qb.push(&quote(&c.name)?);
    }
    qb.push(") VALUES (");
    qb.push_bind(id);
    qb.push(", ");
    qb.push_bind(tenant_id);
    qb.push(", ");
    qb.push_bind(user_id);
    qb.push(", ");
    qb.push_bind(user_id);
    for c in cols {
        qb.push(", ");
        push_typed(&mut qb, c.sql, &c.value)?;
    }
    qb.push(") RETURNING to_jsonb(");
    qb.push(&table_q);
    qb.push(".*) AS rec, updated_at");
    let (rec, ts): (Json<Value>, OffsetDateTime) = qb
        .build_query_as()
        .fetch_one(&mut **tx)
        .await
        .map_err(map_db)?;
    Ok(attach_etag(rec.0, ts))
}

fn push_typed(qb: &mut QueryBuilder<Postgres>, sql: SqlType, v: &Value) -> Result<(), StoreError> {
    if v.is_null() {
        qb.push("NULL");
        return Ok(());
    }
    match sql {
        SqlType::Bool => {
            let Some(b) = v.as_bool() else {
                return Err(StoreError::InvalidIdent);
            };
            qb.push_bind(b);
        }
        SqlType::Int => {
            let Some(i) = v.as_i64() else {
                return Err(StoreError::InvalidIdent);
            };
            qb.push_bind(i);
        }
        SqlType::Uuid => {
            let Some(s) = v.as_str() else {
                return Err(StoreError::InvalidIdent);
            };
            let u = Uuid::parse_str(s).map_err(|_| StoreError::InvalidIdent)?;
            qb.push_bind(u);
        }
        SqlType::Ts => {
            let Some(s) = v.as_str() else {
                return Err(StoreError::InvalidIdent);
            };
            let ts = OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339)
                .map_err(|_| StoreError::InvalidIdent)?;
            qb.push_bind(ts);
        }
        SqlType::Json => {
            qb.push_bind(v.clone());
        }
        SqlType::Date => {
            let Some(s) = v.as_str() else {
                return Err(StoreError::InvalidIdent);
            };
            qb.push_bind(parse_iso_date(s)?);
        }
        SqlType::Numeric => {
            let s = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => return Err(StoreError::InvalidIdent),
            };
            numeric_sql(&s)?;
            qb.push(&s);
        }
        SqlType::Text => match v {
            Value::String(s) => {
                qb.push_bind(s.clone());
            }
            Value::Number(n) => {
                qb.push_bind(n.to_string());
            }
            other => {
                qb.push_bind(other.to_string());
            }
        },
    }
    Ok(())
}

/// Patch writable columns. `if_match` is optional `updated_at`.
#[allow(clippy::too_many_arguments)]
pub async fn update(
    tx: &mut PgTransaction<'_>,
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
    user_id: Uuid,
    cols: &[WriteCol],
    if_match: Option<OffsetDateTime>,
    scope: &ScopeSql,
) -> Result<Value, StoreError> {
    if cols.is_empty() {
        return get(pool, table, tenant_id, id, scope)
            .await?
            .ok_or(StoreError::ObjectNotFound);
    }
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("UPDATE ");
    qb.push(&table_q);
    qb.push(" SET updated_at = now(), updated_by = ");
    qb.push_bind(user_id);
    for c in cols {
        qb.push(", ");
        qb.push(&quote(&c.name)?);
        qb.push(" = ");
        push_typed(&mut qb, c.sql, &c.value)?;
    }
    qb.push(" WHERE tenant_id = ");
    qb.push_bind(tenant_id);
    qb.push(" AND id = ");
    qb.push_bind(id);
    if let Some(ts) = if_match {
        qb.push(" AND updated_at = ");
        qb.push_bind(ts);
    }
    push_scope_and(&mut qb, scope)?;
    qb.push(" RETURNING to_jsonb(");
    qb.push(&table_q);
    qb.push(".*) AS rec, updated_at");
    let row: Option<(Json<Value>, OffsetDateTime)> = qb
        .build_query_as()
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_db)?;
    match row {
        Some((rec, ts)) => Ok(attach_etag(rec.0, ts)),
        None => {
            if if_match.is_some() && get(pool, table, tenant_id, id, scope).await?.is_some() {
                return Err(StoreError::Precondition);
            }
            Err(StoreError::ObjectNotFound)
        }
    }
}

fn push_scope_and(qb: &mut QueryBuilder<Postgres>, scope: &ScopeSql) -> Result<(), StoreError> {
    if scope.deny {
        qb.push(" AND FALSE");
        return Ok(());
    }
    if let Some(branches) = &scope.branches {
        qb.push(" AND (");
        for (i, br) in branches.iter().enumerate() {
            if i > 0 {
                qb.push(" OR ");
            }
            push_and(qb, br)?;
        }
        if branches.is_empty() {
            qb.push("TRUE");
        }
        qb.push(")");
    }
    Ok(())
}

/// Soft-delete (`active = false`).
#[allow(clippy::too_many_arguments)]
pub async fn soft_delete(
    tx: &mut PgTransaction<'_>,
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
    user_id: Uuid,
    if_match: Option<OffsetDateTime>,
    scope: &ScopeSql,
) -> Result<(), StoreError> {
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("UPDATE ");
    qb.push(&table_q);
    qb.push(" SET active = false, updated_at = now(), updated_by = ");
    qb.push_bind(user_id);
    qb.push(" WHERE tenant_id = ");
    qb.push_bind(tenant_id);
    qb.push(" AND id = ");
    qb.push_bind(id);
    qb.push(" AND active = true");
    if let Some(ts) = if_match {
        qb.push(" AND updated_at = ");
        qb.push_bind(ts);
    }
    push_scope_and(&mut qb, scope)?;
    let res = qb.build().execute(&mut **tx).await.map_err(map_db)?;
    if res.rows_affected() == 0 {
        if if_match.is_some() && get(pool, table, tenant_id, id, scope).await?.is_some() {
            return Err(StoreError::Precondition);
        }
        return Err(StoreError::ObjectNotFound);
    }
    Ok(())
}

/// Current ETag for 412 responses.
pub async fn current_etag(
    pool: &PgPool,
    table: &str,
    tenant_id: Uuid,
    id: Uuid,
) -> Result<Option<String>, StoreError> {
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("SELECT updated_at FROM ");
    qb.push(&table_q);
    qb.push(" WHERE tenant_id = ");
    qb.push_bind(tenant_id);
    qb.push(" AND id = ");
    qb.push_bind(id);
    let ts: Option<(OffsetDateTime,)> = qb.build_query_as().fetch_optional(pool).await?;
    Ok(ts.map(|t| etag_of(t.0)))
}

/// One remote record mapped for bulk upsert.
pub struct SyncWrite {
    /// Canonical id (new or existing — insert uses this; conflict ignores it).
    pub id: Uuid,
    /// Remote id.
    pub source_id: String,
    /// Mapped business columns.
    pub cols: Vec<WriteCol>,
}

/// Counts for one page.
#[derive(Debug, Default, Clone, Copy)]
pub struct SyncCounts {
    /// New rows.
    pub inserted: u64,
    /// Changed rows.
    pub updated: u64,
    /// Conflict hits that `IS DISTINCT FROM` skipped.
    pub unchanged: u64,
}

/// Bulk upsert on `(tenant_id, source_system, source_id)`.
pub async fn sync_upsert_page(
    tx: &mut PgTransaction<'_>,
    table: &str,
    tenant_id: Uuid,
    source_system: &str,
    rows: &[SyncWrite],
) -> Result<SyncCounts, StoreError> {
    if rows.is_empty() {
        return Ok(SyncCounts::default());
    }
    let table_q = quote(table)?;
    let col_names: Vec<String> = rows[0].cols.iter().map(|c| c.name.clone()).collect();
    for r in rows {
        if r.cols.len() != col_names.len()
            || r.cols.iter().zip(&col_names).any(|(c, n)| &c.name != n)
        {
            return Err(StoreError::InvalidIdent);
        }
        for c in &r.cols {
            if !ident_ok(&c.name) {
                return Err(StoreError::InvalidIdent);
            }
        }
    }
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("INSERT INTO ");
    qb.push(&table_q);
    qb.push(" (id, tenant_id, source_system, source_id, source_synced_at");
    for n in &col_names {
        qb.push(", ");
        qb.push(&quote(n)?);
    }
    qb.push(") ");
    qb.push_values(rows, |mut b, row| {
        b.push_bind(row.id);
        b.push_bind(tenant_id);
        b.push_bind(source_system.to_string());
        b.push_bind(row.source_id.clone());
        b.push("now()");
        for c in &row.cols {
            let _ = push_typed_separated(&mut b, c.sql, &c.value);
        }
    });
    qb.push(" ON CONFLICT (tenant_id, source_system, source_id) DO UPDATE SET source_synced_at = now(), updated_at = now()");
    for n in &col_names {
        qb.push(", ");
        qb.push(&quote(n)?);
        qb.push(" = EXCLUDED.");
        qb.push(&quote(n)?);
    }
    if !col_names.is_empty() {
        qb.push(" WHERE (");
        for (i, n) in col_names.iter().enumerate() {
            if i > 0 {
                qb.push(", ");
            }
            qb.push(&table_q);
            qb.push(".");
            qb.push(&quote(n)?);
        }
        qb.push(") IS DISTINCT FROM (");
        for (i, n) in col_names.iter().enumerate() {
            if i > 0 {
                qb.push(", ");
            }
            qb.push("EXCLUDED.");
            qb.push(&quote(n)?);
        }
        qb.push(")");
    }
    qb.push(" RETURNING (xmax::text = '0') AS inserted");
    let flags: Vec<(Option<bool>,)> = qb
        .build_query_as()
        .fetch_all(&mut **tx)
        .await
        .map_err(map_db)?;
    let mut counts = SyncCounts::default();
    for (ins,) in &flags {
        if ins.unwrap_or(false) {
            counts.inserted += 1;
        } else {
            counts.updated += 1;
        }
    }
    counts.unchanged = rows.len() as u64 - flags.len() as u64;
    Ok(counts)
}

fn push_typed_separated(
    b: &mut sqlx::query_builder::Separated<'_, Postgres, &str>,
    sql: SqlType,
    v: &Value,
) -> Result<(), StoreError> {
    if v.is_null() {
        b.push("NULL");
        return Ok(());
    }
    match sql {
        SqlType::Bool => {
            let Some(x) = v.as_bool() else {
                return Err(StoreError::InvalidIdent);
            };
            b.push_bind(x);
        }
        SqlType::Int => {
            let Some(x) = v.as_i64() else {
                return Err(StoreError::InvalidIdent);
            };
            b.push_bind(x);
        }
        SqlType::Uuid => {
            let Some(s) = v.as_str() else {
                return Err(StoreError::InvalidIdent);
            };
            let u = Uuid::parse_str(s).map_err(|_| StoreError::InvalidIdent)?;
            b.push_bind(u);
        }
        SqlType::Ts => {
            let Some(s) = v.as_str() else {
                return Err(StoreError::InvalidIdent);
            };
            let ts = OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339)
                .map_err(|_| StoreError::InvalidIdent)?;
            b.push_bind(ts);
        }
        SqlType::Json => {
            b.push_bind(v.clone());
        }
        SqlType::Date => {
            let Some(s) = v.as_str() else {
                return Err(StoreError::InvalidIdent);
            };
            b.push_bind(parse_iso_date(s)?);
        }
        SqlType::Numeric => {
            let s = match v {
                Value::String(s) => s.clone(),
                Value::Number(n) => n.to_string(),
                _ => return Err(StoreError::InvalidIdent),
            };
            numeric_sql(&s)?;
            b.push(&s);
        }
        SqlType::Text => match v {
            Value::String(s) => {
                b.push_bind(s.clone());
            }
            Value::Number(n) => {
                b.push_bind(n.to_string());
            }
            other => {
                b.push_bind(other.to_string());
            }
        },
    }
    Ok(())
}

/// One aggregate group.
#[derive(Debug, Clone)]
pub struct AggGroup {
    /// Group key values in group_by order.
    pub keys: Vec<Option<String>>,
    /// Aggregate value as text.
    pub value: String,
    /// Row count in the group.
    pub count: i64,
}

/// `op` over `field` with optional grouping. Identifiers must be `ident_ok`.
pub async fn aggregate(
    pool: &PgPool,
    q: ListQuery<'_>,
    op: &str,
    field: Option<&str>,
    groups: &[(String, Option<String>)],
    limit: i64,
) -> Result<Vec<AggGroup>, StoreError> {
    let mut select = String::new();
    let mut group_sql = Vec::new();
    for (i, (col, bucket)) in groups.iter().enumerate() {
        if !ident_ok(col) {
            return Err(StoreError::InvalidIdent);
        }
        let expr = match bucket.as_deref() {
            Some("day") => format!("date_trunc('day', t.{col})"),
            Some("week") => format!("date_trunc('week', t.{col})"),
            Some("month") => format!("date_trunc('month', t.{col})"),
            Some("quarter") => format!("date_trunc('quarter', t.{col})"),
            Some("year") => format!("date_trunc('year', t.{col})"),
            Some(_) => return Err(StoreError::InvalidIdent),
            None => format!("t.{col}"),
        };
        if i > 0 {
            select.push_str(", ");
        }
        select.push_str(&format!("{expr}::text AS g{i}"));
        group_sql.push(expr);
    }
    let agg = match (op, field) {
        ("count", _) => "count(*)::text".to_string(),
        ("sum", Some(f)) if ident_ok(f) => format!("coalesce(sum(t.{f})::text, '0')"),
        ("avg", Some(f)) if ident_ok(f) => format!("coalesce(avg(t.{f})::text, '0')"),
        ("min", Some(f)) if ident_ok(f) => format!("min(t.{f})::text"),
        ("max", Some(f)) if ident_ok(f) => format!("max(t.{f})::text"),
        _ => return Err(StoreError::InvalidIdent),
    };
    if !select.is_empty() {
        select.push_str(", ");
    }
    select.push_str(&format!("{agg} AS value, count(*)::bigint AS n"));
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("SELECT ");
    qb.push(&select);
    push_where(&mut qb, &q)?;
    if !group_sql.is_empty() {
        qb.push(" GROUP BY ");
        qb.push(group_sql.join(", "));
        qb.push(" ORDER BY value DESC NULLS LAST");
    }
    qb.push(" LIMIT ");
    qb.push_bind(limit);
    let rows = qb.build().fetch_all(pool).await?;
    let mut out = Vec::new();
    for row in rows {
        let mut keys = Vec::new();
        for i in 0..groups.len() {
            let k: Option<String> = row.try_get(format!("g{i}").as_str()).ok().flatten();
            keys.push(k);
        }
        let value: String = row.try_get("value").unwrap_or_else(|_| "0".into());
        let count: i64 = row.try_get("n").unwrap_or(0);
        out.push(AggGroup { keys, value, count });
    }
    Ok(out)
}

/// Soft-delete rows from a full sync that were not in `keep_ids`.
pub async fn deactivate_unseen(
    tx: &mut PgTransaction<'_>,
    table: &str,
    tenant_id: Uuid,
    source_system: &str,
    keep_ids: &[String],
) -> Result<u64, StoreError> {
    let table_q = quote(table)?;
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new("UPDATE ");
    qb.push(&table_q);
    qb.push(" SET active = false, updated_at = now() WHERE tenant_id = ");
    qb.push_bind(tenant_id);
    qb.push(" AND COALESCE(source_system, '') = ");
    qb.push_bind(source_system);
    qb.push(" AND active AND COALESCE(source_id, '') <> ALL(");
    qb.push_bind(keep_ids.to_vec());
    qb.push(")");
    let res = qb.build().execute(&mut **tx).await?;
    Ok(res.rows_affected())
}
