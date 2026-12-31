//! Saved report views and scheduled reports (agent_docs/design.md §22.2, decisions D3 and D4).
//!
//! A view is a registered report with chosen parameters, columns and sorting, private to its owner
//! or shared with the tenant. A schedule sends a view by email to users of the tenant: it runs
//! with its owner's permissions, and each recipient must also be allowed to run the report, or is
//! skipped (decision D4), checked at every run. Each run is recorded; a failed run is tried once
//! more 15 minutes later. A file bigger than `report_attachment_max_mb` is kept for 7 days as a
//! one-time download for the recipients instead of being attached.

use std::collections::HashMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use super::registry::{self, ReportResult};
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{db_time, local_to_utc, warehouse_tz, AppState, FlowError, FlowResult};

// ------------------------------------------------------------------------------ views

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportView {
    pub id: i64,
    pub report_id: String,
    pub report_name: String,
    pub name: String,
    pub params: HashMap<String, String>,
    /// Column keys in order (empty = every column)
    pub columns: Vec<String>,
    pub sort_column: Option<String>,
    pub sort_desc: bool,
    pub owner_id: i64,
    pub owner_name: Option<String>,
    pub shared: bool,
    /// The caller owns it
    pub mine: bool,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportViewDto {
    pub report_id: String,
    pub name: String,
    #[serde(default)]
    pub params: HashMap<String, String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub sort_column: Option<String>,
    #[serde(default)]
    pub sort_desc: bool,
    #[serde(default)]
    pub shared: bool,
}

#[derive(FromRow)]
struct ViewRow {
    id: i64,
    report_id: String,
    name: String,
    params: String,
    columns: String,
    sort_column: Option<String>,
    sort_desc: bool,
    owner_id: i64,
    owner_name: Option<String>,
    shared: bool,
    updated_at: Option<String>,
}

const VIEW_SELECT: &str = "SELECT v.id, v.report_id, v.name, v.params, v.columns, v.sort_column, v.sort_desc, v.owner_id,
        NULLIF(TRIM(COALESCE(u.first_name, '') || ' ' || COALESCE(u.last_name, '')), '') AS owner_name, v.shared,
        strftime('%Y-%m-%dT%H:%M:%SZ', v.updated_at) AS updated_at
    FROM report_views v LEFT JOIN users u ON u.id = v.owner_id WHERE v.active";

fn to_view(r: ViewRow, user_id: i64) -> ReportView {
    ReportView {
        report_name: registry::find(&r.report_id).map(|d| d.name.to_string()).unwrap_or_else(|_| r.report_id.clone()),
        params: serde_json::from_str(&r.params).unwrap_or_default(),
        columns: serde_json::from_str(&r.columns).unwrap_or_default(),
        mine: r.owner_id == user_id,
        id: r.id,
        report_id: r.report_id,
        name: r.name,
        sort_column: r.sort_column,
        sort_desc: r.sort_desc,
        owner_id: r.owner_id,
        owner_name: r.owner_name,
        shared: r.shared,
        updated_at: r.updated_at,
    }
}

/// The views the user may see and run: their own and the shared ones, of reports they may run.
pub async fn list_views(conn: &mut SqliteConnection, user: &AuthenticatedUser) -> FlowResult<Vec<ReportView>> {
    let rows: Vec<ViewRow> = query_as(sqlx::AssertSqlSafe(format!("{VIEW_SELECT} AND (v.owner_id = ? OR v.shared) ORDER BY v.name, v.id")))
        .bind(user.user_id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows.into_iter().filter(|r| registry::find(&r.report_id).is_ok_and(|d| registry::may_run(user, d))).map(|r| to_view(r, user.user_id)).collect())
}

/// A view the user may see (their own or shared) of a report they may run.
pub async fn get_view(conn: &mut SqliteConnection, user: &AuthenticatedUser, id: i64) -> FlowResult<ReportView> {
    let row: Option<ViewRow> = query_as(sqlx::AssertSqlSafe(format!("{VIEW_SELECT} AND v.id = ? AND (v.owner_id = ? OR v.shared)")))
        .bind(id)
        .bind(user.user_id)
        .fetch_optional(&mut *conn)
        .await?;
    let row = row.ok_or_else(|| FlowError::NotFound(format!("Report view {id}")))?;
    let report = registry::find(&row.report_id)?;
    if !registry::may_run(user, report) {
        return Err(FlowError::NotFound(format!("Report view {id}")));
    }
    Ok(to_view(row, user.user_id))
}

fn check_view(app: &AppState, user: &AuthenticatedUser, dto: &ReportViewDto) -> FlowResult<()> {
    let report = registry::find(&dto.report_id)?;
    if !registry::may_run(user, report) {
        return Err(FlowError::Invalid(format!("You may not run {}", report.name)));
    }
    let name = dto.name.trim();
    if name.is_empty() || name.chars().count() > 128 {
        return Err(FlowError::Invalid("A view needs a name of up to 128 characters".to_string()));
    }
    // The parameters and columns must make a runnable report.
    registry::resolve_params(app, report, &dto.params)?;
    registry::pick_columns(report, &dto.columns)?;
    if let Some(s) = dto.sort_column.as_deref().filter(|s| !s.is_empty()) {
        if !report.columns.iter().any(|c| c.key == s) {
            return Err(FlowError::Invalid(format!("{} has no column {s}", report.id)));
        }
    }
    Ok(())
}

fn params_json(dto: &ReportViewDto) -> String {
    let clean: HashMap<&String, String> = dto.params.iter().map(|(k, v)| (k, v.trim().to_string())).filter(|(_, v)| !v.is_empty()).collect();
    serde_json::to_string(&clean).unwrap_or_else(|_| "{}".to_string())
}

pub async fn create_view(app: &AppState, conn: &mut SqliteConnection, user: &AuthenticatedUser, dto: &ReportViewDto) -> FlowResult<i64> {
    check_view(app, user, dto)?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO report_views (report_id, name, params, columns, sort_column, sort_desc, owner_id, shared) VALUES (?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&dto.report_id)
    .bind(dto.name.trim())
    .bind(params_json(dto))
    .bind(serde_json::to_string(&dto.columns).unwrap_or_else(|_| "[]".to_string()))
    .bind(dto.sort_column.as_deref().filter(|s| !s.is_empty()))
    .bind(dto.sort_desc)
    .bind(user.user_id)
    .bind(dto.shared)
    .fetch_one(&mut *conn)
    .await?
    ;
    Ok(id)
}

async fn owned(conn: &mut SqliteConnection, table: &str, id: i64, user: &AuthenticatedUser, what: &str) -> FlowResult<()> {
    let owner: Option<i64> = query_scalar(sqlx::AssertSqlSafe(format!("SELECT owner_id FROM {table} WHERE id = ? AND active"))).bind(id).fetch_optional(&mut *conn).await?;
    match owner {
        None => Err(FlowError::NotFound(format!("{what} {id}"))),
        Some(o) if o != user.user_id => Err(FlowError::Invalid(format!("Only its owner may change {} {id}", what.to_lowercase()))),
        _ => Ok(()),
    }
}

pub async fn update_view(app: &AppState, conn: &mut SqliteConnection, user: &AuthenticatedUser, id: i64, dto: &ReportViewDto) -> FlowResult<()> {
    owned(conn, "report_views", id, user, "Report view").await?;
    check_view(app, user, dto)?;
    query(
        "UPDATE report_views SET report_id = ?, name = ?, params = ?, columns = ?, sort_column = ?, sort_desc = ?, shared = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?",
    )
    .bind(&dto.report_id)
    .bind(dto.name.trim())
    .bind(params_json(dto))
    .bind(serde_json::to_string(&dto.columns).unwrap_or_else(|_| "[]".to_string()))
    .bind(dto.sort_column.as_deref().filter(|s| !s.is_empty()))
    .bind(dto.sort_desc)
    .bind(dto.shared)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Removes a view and stops its schedules.
pub async fn delete_view(conn: &mut SqliteConnection, user: &AuthenticatedUser, id: i64) -> FlowResult<()> {
    owned(conn, "report_views", id, user, "Report view").await?;
    query("UPDATE report_views SET active = false, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(id).execute(&mut *conn).await?;
    query("UPDATE report_schedules SET active = false, next_run_at = NULL, retry_at = NULL, updated_at = CURRENT_TIMESTAMP WHERE view_id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn run_view(app: &AppState, user: &AuthenticatedUser, view: &ReportView) -> FlowResult<ReportResult> {
    let report = registry::find(&view.report_id)?;
    registry::run(app, user, report, &view.params, &view.columns, view.sort_column.as_deref(), view.sort_desc).await
}

// ------------------------------------------------------------------------------ schedules

pub const FREQUENCIES: [&str; 3] = ["DAILY", "WEEKLY", "MONTHLY"];

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportSchedule {
    pub id: i64,
    pub view_id: i64,
    pub view_name: String,
    pub report_id: String,
    /// CSV or XLSX
    pub format: String,
    /// DAILY, WEEKLY or MONTHLY
    pub frequency: String,
    /// WEEKLY: 1 = Monday … 7 = Sunday
    pub weekday: Option<i64>,
    /// MONTHLY: 1–28
    pub month_day: Option<i64>,
    /// HH:MM in the warehouse's time zone
    pub run_time: String,
    pub warehouse_id: i64,
    pub time_zone: String,
    /// User ids
    pub recipients: Vec<i64>,
    pub owner_id: i64,
    pub active: bool,
    pub next_run_at: Option<String>,
    pub last_run_at: Option<String>,
    /// SENT, PARTIAL, FAILED or EMPTY
    pub last_status: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportScheduleDto {
    pub view_id: i64,
    /// CSV (default) or XLSX
    #[serde(default)]
    pub format: Option<String>,
    pub frequency: String,
    #[serde(default)]
    pub weekday: Option<i64>,
    #[serde(default)]
    pub month_day: Option<i64>,
    /// HH:MM (default 07:00)
    #[serde(default)]
    pub run_time: Option<String>,
    /// Whose time zone (0 = the global one)
    #[serde(default)]
    pub warehouse_id: i64,
    pub recipients: Vec<i64>,
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

/// One run of a schedule.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportRun {
    pub id: i64,
    pub schedule_id: i64,
    pub ran_at: Option<String>,
    pub attempt: i64,
    pub rows_count: i64,
    /// JSON array of user ids
    pub sent_to: String,
    /// JSON array of user ids not allowed to see the report, inactive or without an email
    pub skipped: String,
    pub status: String,
    pub error: Option<String>,
}

#[derive(FromRow)]
struct ScheduleRow {
    id: i64,
    view_id: i64,
    view_name: String,
    report_id: String,
    format: String,
    frequency: String,
    weekday: Option<i64>,
    month_day: Option<i64>,
    run_time: String,
    warehouse_id: i64,
    recipients: String,
    owner_id: i64,
    active: bool,
    next_run_at: Option<String>,
    last_run_at: Option<String>,
    last_status: Option<String>,
}

const SCHEDULE_SELECT: &str = "SELECT s.id, s.view_id, v.name AS view_name, v.report_id, s.format, s.frequency, s.weekday, s.month_day, s.run_time,
        s.warehouse_id, s.recipients, s.owner_id, s.active, strftime('%Y-%m-%dT%H:%M:%SZ', s.next_run_at) AS next_run_at,
        strftime('%Y-%m-%dT%H:%M:%SZ', s.last_run_at) AS last_run_at, s.last_status
    FROM report_schedules s JOIN report_views v ON v.id = s.view_id";

fn to_schedule(app: &AppState, r: ScheduleRow) -> ReportSchedule {
    ReportSchedule {
        time_zone: warehouse_tz(app, r.warehouse_id).name().to_string(),
        recipients: serde_json::from_str(&r.recipients).unwrap_or_default(),
        id: r.id,
        view_id: r.view_id,
        view_name: r.view_name,
        report_id: r.report_id,
        format: r.format,
        frequency: r.frequency,
        weekday: r.weekday,
        month_day: r.month_day,
        run_time: r.run_time,
        warehouse_id: r.warehouse_id,
        owner_id: r.owner_id,
        active: r.active,
        next_run_at: r.next_run_at,
        last_run_at: r.last_run_at,
        last_status: r.last_status,
    }
}

/// The next time after `after` that the schedule falls on, in UTC.
pub fn next_run(app: &AppState, warehouse_id: i64, frequency: &str, weekday: Option<i64>, month_day: Option<i64>, run_time: &str, after: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let tz = warehouse_tz(app, warehouse_id);
    let time = NaiveTime::parse_from_str(run_time, "%H:%M").ok()?;
    let mut day: NaiveDate = after.with_timezone(&tz).date_naive();
    for _ in 0..400 {
        let fits = match frequency {
            "DAILY" => true,
            "WEEKLY" => day.weekday().number_from_monday() as i64 == weekday.unwrap_or(1),
            "MONTHLY" => day.day() as i64 == month_day.unwrap_or(1),
            _ => return None,
        };
        if fits {
            let at = local_to_utc(tz, NaiveDateTime::new(day, time));
            if at > after {
                return Some(at);
            }
        }
        day += Duration::days(1);
    }
    None
}

async fn check_recipients(conn: &mut SqliteConnection, recipients: &[i64]) -> FlowResult<()> {
    if recipients.is_empty() || recipients.len() > 50 {
        return Err(FlowError::Invalid("A schedule needs 1 to 50 recipients".to_string()));
    }
    for id in recipients {
        let found: Option<i64> = query_scalar("SELECT id FROM users WHERE id = ? AND active").bind(id).fetch_optional(&mut *conn).await?;
        if found.is_none() {
            return Err(FlowError::Invalid(format!("Recipient {id} isn't an active user")));
        }
    }
    Ok(())
}

struct Checked {
    format: String,
    frequency: String,
    weekday: Option<i64>,
    month_day: Option<i64>,
    run_time: String,
    recipients: String,
}

async fn check_schedule(conn: &mut SqliteConnection, user: &AuthenticatedUser, dto: &ReportScheduleDto) -> FlowResult<Checked> {
    get_view(conn, user, dto.view_id).await?;
    let format = dto.format.as_deref().unwrap_or("CSV").trim().to_ascii_uppercase();
    if format != "CSV" && format != "XLSX" {
        return Err(FlowError::Invalid("format must be CSV or XLSX".to_string()));
    }
    let frequency = dto.frequency.trim().to_ascii_uppercase();
    if !FREQUENCIES.contains(&frequency.as_str()) {
        return Err(FlowError::Invalid("frequency must be DAILY, WEEKLY or MONTHLY".to_string()));
    }
    let weekday = if frequency == "WEEKLY" { Some(dto.weekday.unwrap_or(1)) } else { None };
    if weekday.is_some_and(|d| !(1..=7).contains(&d)) {
        return Err(FlowError::Invalid("weekday is 1 (Monday) to 7 (Sunday)".to_string()));
    }
    let month_day = if frequency == "MONTHLY" { Some(dto.month_day.unwrap_or(1)) } else { None };
    if month_day.is_some_and(|d| !(1..=28).contains(&d)) {
        return Err(FlowError::Invalid("monthDay is 1 to 28".to_string()));
    }
    let run_time = dto.run_time.as_deref().unwrap_or("07:00").trim().to_string();
    if run_time.len() != 5 || NaiveTime::parse_from_str(&run_time, "%H:%M").is_err() {
        return Err(FlowError::Invalid("runTime is HH:MM".to_string()));
    }
    let mut recipients = dto.recipients.clone();
    recipients.sort_unstable();
    recipients.dedup();
    check_recipients(conn, &recipients).await?;
    Ok(Checked { format, frequency, weekday, month_day, run_time, recipients: serde_json::to_string(&recipients).unwrap() })
}

pub async fn list_schedules(app: &AppState, conn: &mut SqliteConnection, owner: Option<i64>) -> FlowResult<Vec<ReportSchedule>> {
    let rows: Vec<ScheduleRow> = query_as(sqlx::AssertSqlSafe(format!("{SCHEDULE_SELECT} WHERE v.active AND (? = 0 OR s.owner_id = ?) ORDER BY s.id")))
        .bind(owner.unwrap_or(0))
        .bind(owner.unwrap_or(0))
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows.into_iter().map(|r| to_schedule(app, r)).collect())
}

pub async fn get_schedule(app: &AppState, conn: &mut SqliteConnection, id: i64) -> FlowResult<ReportSchedule> {
    let row: Option<ScheduleRow> = query_as(sqlx::AssertSqlSafe(format!("{SCHEDULE_SELECT} WHERE s.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    row.map(|r| to_schedule(app, r)).ok_or_else(|| FlowError::NotFound(format!("Report schedule {id}")))
}

pub async fn create_schedule(app: &AppState, conn: &mut SqliteConnection, user: &AuthenticatedUser, dto: &ReportScheduleDto) -> FlowResult<i64> {
    let c = check_schedule(conn, user, dto).await?;
    let next = if dto.active { next_run(app, dto.warehouse_id, &c.frequency, c.weekday, c.month_day, &c.run_time, Utc::now()).map(db_time) } else { None };
    Ok(sqlx::query_scalar::<_, i64>(
        "INSERT INTO report_schedules (view_id, format, frequency, weekday, month_day, run_time, warehouse_id, recipients, owner_id, active, next_run_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(dto.view_id)
    .bind(&c.format)
    .bind(&c.frequency)
    .bind(c.weekday)
    .bind(c.month_day)
    .bind(&c.run_time)
    .bind(dto.warehouse_id)
    .bind(&c.recipients)
    .bind(user.user_id)
    .bind(dto.active)
    .bind(next)
    .fetch_one(&mut *conn)
    .await?
    )
}

pub async fn update_schedule(app: &AppState, conn: &mut SqliteConnection, user: &AuthenticatedUser, id: i64, dto: &ReportScheduleDto) -> FlowResult<()> {
    owned_schedule(conn, user, id).await?;
    let c = check_schedule(conn, user, dto).await?;
    let next = if dto.active { next_run(app, dto.warehouse_id, &c.frequency, c.weekday, c.month_day, &c.run_time, Utc::now()).map(db_time) } else { None };
    query(
        "UPDATE report_schedules SET view_id = ?, format = ?, frequency = ?, weekday = ?, month_day = ?, run_time = ?, warehouse_id = ?, recipients = ?,
             active = ?, next_run_at = ?, retry_at = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(dto.view_id)
    .bind(&c.format)
    .bind(&c.frequency)
    .bind(c.weekday)
    .bind(c.month_day)
    .bind(&c.run_time)
    .bind(dto.warehouse_id)
    .bind(&c.recipients)
    .bind(dto.active)
    .bind(next)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn owned_schedule(conn: &mut SqliteConnection, user: &AuthenticatedUser, id: i64) -> FlowResult<()> {
    let owner: Option<i64> = query_scalar("SELECT owner_id FROM report_schedules WHERE id = ?").bind(id).fetch_optional(&mut *conn).await?;
    match owner {
        None => Err(FlowError::NotFound(format!("Report schedule {id}"))),
        Some(o) if o != user.user_id && !crate::auth::rbac::has(user, crate::auth::rbac::Permission::ManageSettings) => {
            Err(FlowError::Invalid(format!("Only its owner may change report schedule {id}")))
        }
        _ => Ok(()),
    }
}

/// Deletes a schedule (its runs stay).
pub async fn delete_schedule(conn: &mut SqliteConnection, user: &AuthenticatedUser, id: i64) -> FlowResult<()> {
    owned_schedule(conn, user, id).await?;
    query("UPDATE report_schedules SET active = false, next_run_at = NULL, retry_at = NULL, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(id).execute(&mut *conn).await?;
    Ok(())
}

pub async fn runs(conn: &mut SqliteConnection, id: i64) -> FlowResult<Vec<ReportRun>> {
    Ok(query_as(
        "SELECT id, schedule_id, strftime('%Y-%m-%dT%H:%M:%SZ', ran_at) AS ran_at, attempt, rows_count, sent_to, skipped, status, error
         FROM report_runs WHERE schedule_id = ? ORDER BY id DESC LIMIT 100",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?)
}

/// Someone a schedule can be sent to: names only, never their email address.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportRecipient {
    pub id: i64,
    pub name: String,
    /// They have an email address to send to
    pub has_email: bool,
    /// They may run the report (when one was asked about); otherwise they would be skipped
    pub allowed: bool,
}

/// The tenant's active staff users, and whether each may receive the report.
pub async fn recipients(conn: &mut SqliteConnection, report_id: Option<&str>) -> FlowResult<Vec<ReportRecipient>> {
    let report = report_id.map(registry::find).transpose()?;
    let rows: Vec<(i64, String, String, Option<String>)> = query_as(
        "SELECT id, role, COALESCE(NULLIF(TRIM(COALESCE(first_name, '') || ' ' || COALESCE(last_name, '')), ''), username), email_address
         FROM users WHERE active AND role NOT IN ('carrier', 'reporting') ORDER BY 3",
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, role, name, email)| ReportRecipient {
            allowed: report.is_none_or(|r| registry::may_run(&AuthenticatedUser { user_id: id, role, api_key_id: None }, r)),
            id,
            name,
            has_email: email.is_some_and(|e| e.contains('@')),
        })
        .collect())
}

// ------------------------------------------------------------------------------ running

async fn user_as(conn: &mut SqliteConnection, id: i64) -> FlowResult<Option<(AuthenticatedUser, Option<String>)>> {
    let row: Option<(String, Option<String>)> = query_as("SELECT role, email_address FROM users WHERE id = ? AND active").bind(id).fetch_optional(&mut *conn).await?;
    Ok(row.map(|(role, email)| (AuthenticatedUser { user_id: id, role, api_key_id: None }, email.filter(|e| e.contains('@')))))
}


/// Runs a schedule now: builds the file as its owner, sends it to the recipients allowed to see
/// it, and records the run. Returns the run.
pub async fn run_schedule(app: &AppState, id: i64, attempt: i64) -> FlowResult<ReportRun> {
    let mut conn = app.pool.acquire().await?;
    let s = get_schedule(app, &mut conn, id).await?;
    // The run is recorded first, so a download kept for it can refer to it.
    let run_id = sqlx::query_scalar::<_, i64>("INSERT INTO report_runs (schedule_id, attempt, status) VALUES (?, ?, 'FAILED') RETURNING id").bind(id).bind(attempt).fetch_one(&mut *conn).await?;
    let (status, rows, sent, skipped, error) = match build_and_send(app, &mut conn, &s, run_id).await {
        Ok(o) => o,
        Err(e) => ("FAILED".to_string(), 0, vec![], vec![], Some(e)),
    };
    query("UPDATE report_runs SET rows_count = ?, sent_to = ?, skipped = ?, status = ?, error = ? WHERE id = ?")
        .bind(rows)
        .bind(serde_json::to_string(&sent).unwrap())
        .bind(serde_json::to_string(&skipped).unwrap())
        .bind(&status)
        .bind(error.as_deref().map(|e| e.chars().take(1000).collect::<String>()))
        .bind(run_id)
        .execute(&mut *conn)
        .await?;
    let retry = (status == "FAILED" && attempt == 1).then(|| db_time(Utc::now() + Duration::minutes(15)));
    query("UPDATE report_schedules SET last_run_at = CURRENT_TIMESTAMP, last_status = ?, retry_at = ? WHERE id = ?")
        .bind(&status)
        .bind(retry)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(query_as(
        "SELECT id, schedule_id, strftime('%Y-%m-%dT%H:%M:%SZ', ran_at) AS ran_at, attempt, rows_count, sent_to, skipped, status, error FROM report_runs WHERE id = ?",
    )
    .bind(run_id)
    .fetch_one(&mut *conn)
    .await?)
}

type Outcome = (String, i64, Vec<i64>, Vec<i64>, Option<String>);

async fn build_and_send(app: &AppState, conn: &mut SqliteConnection, s: &ReportSchedule, run_id: i64) -> Result<Outcome, String> {
    let (owner, _) = user_as(conn, s.owner_id).await.map_err(|e| format!("{e:?}"))?.ok_or("The schedule's owner is no longer an active user")?;
    let view = get_view(conn, &owner, s.view_id).await.map_err(|_| "The owner can no longer see the view or run its report".to_string())?;
    let report = registry::find(&view.report_id).map_err(|e| format!("{e:?}"))?;
    let result = run_view(app, &owner, &view).await.map_err(|e| format!("{e:?}"))?;
    let (ext, content_type, data) = if s.format == "XLSX" {
        ("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", registry::to_xlsx(&result).map_err(|e| format!("{e:?}"))?)
    } else {
        ("csv", "text/csv; charset=utf-8", registry::to_csv(&result).into_bytes())
    };
    let file_name = registry::file_name(&result, ext);
    let mut sent = Vec::new();
    let mut skipped = Vec::new();
    let mut to = Vec::new();
    for r in &s.recipients {
        match user_as(conn, *r).await.map_err(|e| format!("{e:?}"))? {
            Some((u, Some(email))) if registry::may_run(&u, report) => to.push((*r, email)),
            _ => skipped.push(*r),
        }
    }
    let max = app.get_setting_as_i64_or_default(0, "report_attachment_max_mb", 10).max(0) as usize * 1024 * 1024;
    let params: Vec<String> = { let mut p: Vec<String> = result.params.iter().map(|(k, v)| format!("{k}: {v}")).collect(); p.sort(); p };
    let mut text = format!("{} ({}), {} rows.\n{}\n", view.name, report.name, result.total, params.join("\n"));
    let attach = data.len() <= max;
    if !attach && !to.is_empty() {
        let token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
        query("INSERT INTO report_downloads (token, run_id, file_name, content_type, data, expires_at) VALUES (?, ?, ?, ?, ?, ?)")
            .bind(&token)
            .bind(run_id)
            .bind(&file_name)
            .bind(content_type)
            .bind(&data)
            .bind(db_time(Utc::now() + Duration::days(7)))
            .execute(&mut *conn)
            .await
            .map_err(|e| e.to_string())?;
        let size = data.len() as f64 / 1_048_576.0;
        // Without the web app's address a bare path is no link: say where to find it instead.
        text.push_str(&match app.config.web_url() {
            Some(base) => format!("\nThe file is too big to attach ({size:.1} MB). Sign in and download it once, within 7 days:\n{base}/reports/downloads/{token}\n"),
            None => format!(
                "\nThe file is too big to attach ({size:.1} MB). Sign in to OpenWMS and open /reports/downloads/{token} to download it once, within 7 days.\n"
            ),
        });
    }
    let subject = format!("Report: {}", view.name);
    let mut failures = Vec::new();
    for (id, email) in &to {
        let attachment = attach.then(|| (file_name.clone(), content_type, data.clone()));
        match crate::notifications::send_email_with(app, email, &subject, text.clone(), None, attachment).await {
            Ok(()) => sent.push(*id),
            Err(e) => failures.push(format!("{id}: {e}")),
        }
    }
    let status = if sent.is_empty() && !to.is_empty() {
        "FAILED"
    } else if !failures.is_empty() || (!skipped.is_empty() && !sent.is_empty()) {
        "PARTIAL"
    } else if sent.is_empty() {
        "FAILED"
    } else if result.total == 0 {
        "EMPTY"
    } else {
        "SENT"
    };
    let error = if !failures.is_empty() {
        Some(failures.join("; "))
    } else if sent.is_empty() {
        Some("No recipient may see this report".to_string())
    } else {
        None
    };
    Ok((status.to_string(), result.total as i64, sent, skipped, error))
}

/// Runs the schedules that are due, and retries the failed ones. Each is claimed by moving its
/// next run on first, so two loops never send it twice. Returns how many ran.
pub async fn run_due(app: &AppState) -> FlowResult<i64> {
    let now = Utc::now();
    let due: Vec<(i64, Option<String>, Option<String>, String, Option<i64>, Option<i64>, String, i64)> = query_as(
        "SELECT id, next_run_at, retry_at, frequency, weekday, month_day, run_time, warehouse_id FROM report_schedules
         WHERE active AND ((next_run_at IS NOT NULL AND next_run_at <= ?1) OR (retry_at IS NOT NULL AND retry_at <= ?1))",
    )
    .bind(db_time(now))
    .fetch_all(&app.pool)
    .await?;
    let mut ran = 0;
    for (id, next, retry, frequency, weekday, month_day, run_time, wh) in due {
        let now_s = db_time(now);
        let is_retry = retry.as_deref().is_some_and(|r| r <= now_s.as_str()) && !next.as_deref().is_some_and(|n| n <= now_s.as_str());
        let claimed = if is_retry {
            query("UPDATE report_schedules SET retry_at = NULL WHERE id = ? AND retry_at IS ?").bind(id).bind(&retry).execute(&app.pool).await?.rows_affected() == 1
        } else {
            let following = next_run(app, wh, &frequency, weekday, month_day, &run_time, now).map(db_time);
            query("UPDATE report_schedules SET next_run_at = ?, retry_at = NULL WHERE id = ? AND next_run_at IS ?")
                .bind(following)
                .bind(id)
                .bind(&next)
                .execute(&app.pool)
                .await?
                .rows_affected()
                == 1
        };
        if claimed {
            run_schedule(app, id, if is_retry { 2 } else { 1 }).await?;
            ran += 1;
        }
    }
    // Expired downloads go.
    query("DELETE FROM report_downloads WHERE expires_at < ?").bind(db_time(now)).execute(&app.pool).await?;
    Ok(ran)
}

/// A kept report file: once, by a recipient of its run, before it expires.
pub async fn take_download(conn: &mut SqliteConnection, user: &AuthenticatedUser, token: &str) -> FlowResult<(String, String, Vec<u8>)> {
    let row: Option<(String, String, Vec<u8>, String, Option<String>, String)> = query_as(
        "SELECT d.file_name, d.content_type, d.data, d.expires_at, d.downloaded_at, r.sent_to FROM report_downloads d JOIN report_runs r ON r.id = d.run_id WHERE d.token = ?",
    )
    .bind(token)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((file_name, content_type, data, expires, downloaded, sent_to)) = row else {
        return Err(FlowError::NotFound("Report download".to_string()));
    };
    let recipients: Vec<i64> = serde_json::from_str(&sent_to).unwrap_or_default();
    if !recipients.contains(&user.user_id) {
        return Err(FlowError::NotFound("Report download".to_string()));
    }
    if downloaded.is_some() || expires < db_time(Utc::now()) {
        return Err(FlowError::Conflict("This report was already downloaded, or has expired".to_string()));
    }
    let taken = query("UPDATE report_downloads SET downloaded_at = CURRENT_TIMESTAMP, downloaded_by = ? WHERE token = ? AND downloaded_at IS NULL")
        .bind(user.user_id)
        .bind(token)
        .execute(&mut *conn)
        .await?
        .rows_affected();
    if taken != 1 {
        return Err(FlowError::Conflict("This report was already downloaded".to_string()));
    }
    Ok((file_name, content_type, data))
}
