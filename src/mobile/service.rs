//! Mobile worker profile, shifts, clock in/out and timecard.
//!
//! Model (agent_docs/design.md §12): a worker is assigned to shifts through `shift_workers`,
//! and every punch is a `timeclock` row linked to the assignment it was made against.

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use sqlx::{query, query_as, FromRow, SqlitePool};

use crate::common::{AppState, DbError, ServiceError};
use crate::workers::{convert_user_punches, find_timeclocks, Timeclock};

use super::{domain::{MobileShift, MobileWorker}, dto::{MobilePunchTimeDto, MobileTimecardDto}};

/// Default for the `max_early_clock_in_min` / `max_early_clock_out_min` settings.
const DEFAULT_EARLY_MIN: i64 = 10;

#[derive(Debug, FromRow)]
struct WorkerRow {
    worker_id: i64,
    user_id: i64,
    default_warehouse_id: i64,
    role: String,
    username: String,
    first_name: String,
    last_name: String,
    email_address: String,
}

/// A worker's assignment to one shift.
#[derive(Debug, Clone, FromRow)]
struct Assignment {
    shift_worker_id: i64,
    shift_id: i64,
    warehouse_id: i64,
    start_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct Punch {
    id: i64,
    clock_in: DateTime<Utc>,
    clock_out: Option<DateTime<Utc>>,
    shift_worker_id: Option<i64>,
}

/// Timestamps are stored as `YYYY-MM-DD HH:MM:SS` in UTC, like the rest of the data.
fn db_time(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%d %H:%M:%S").to_string()
}

const ASSIGNMENT_COLUMNS: &str = "sw.id AS shift_worker_id, s.id AS shift_id, s.warehouse_id, s.start_time, s.end_time
    FROM shift_workers sw
    JOIN shifts s ON s.id = sw.shift_id
    JOIN workers w ON w.id = sw.worker_id";

/// The user's shift assignments that haven't ended at `now`, earliest first.
async fn find_open_assignments(user_id: i64, now: DateTime<Utc>, pool: &SqlitePool) -> Result<Vec<Assignment>, DbError> {
    let sql = format!("SELECT {ASSIGNMENT_COLUMNS}
        WHERE w.user_id = ? AND sw.active AND s.active AND datetime(s.end_time) > datetime(?)
        ORDER BY datetime(s.start_time) ASC
        LIMIT 50");
    Ok(query_as(sqlx::AssertSqlSafe(sql)).bind(user_id).bind(db_time(now)).fetch_all(pool).await?)
}

async fn find_assignment(shift_worker_id: i64, pool: &SqlitePool) -> Result<Option<Assignment>, DbError> {
    let sql = format!("SELECT {ASSIGNMENT_COLUMNS} WHERE sw.id = ?");
    Ok(query_as(sqlx::AssertSqlSafe(sql)).bind(shift_worker_id).fetch_optional(pool).await?)
}

/// The user's punch that has no clock-out yet, if any.
async fn find_open_punch(user_id: i64, pool: &SqlitePool) -> Result<Option<Punch>, DbError> {
    Ok(query_as("SELECT id, clock_in, clock_out, shift_worker_id FROM timeclock
        WHERE user_id = ? AND clock_out IS NULL
        ORDER BY datetime(clock_in) DESC LIMIT 1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?)
}

async fn find_latest_punch_for_assignment(shift_worker_id: i64, pool: &SqlitePool) -> Result<Option<Punch>, DbError> {
    Ok(query_as("SELECT id, clock_in, clock_out, shift_worker_id FROM timeclock
        WHERE shift_worker_id = ?
        ORDER BY datetime(clock_in) DESC LIMIT 1")
        .bind(shift_worker_id)
        .fetch_optional(pool)
        .await?)
}

fn early_clock_in_min(app_state: &AppState, warehouse_id: i64) -> i64 {
    app_state.get_setting_as_i64_or_default(warehouse_id, "max_early_clock_in_min", DEFAULT_EARLY_MIN)
}

fn early_clock_out_min(app_state: &AppState, warehouse_id: i64) -> i64 {
    app_state.get_setting_as_i64_or_default(warehouse_id, "max_early_clock_out_min", DEFAULT_EARLY_MIN)
}

/// The worker's profile with their current or next shift and clock state.
///
/// While the worker is clocked in, the shift is the one their open punch belongs to.
/// Otherwise it is their current or next shift, with that shift's latest punch, if any.
/// Returns `None` if the user is not a worker.
pub async fn find_worker_info(user_id: i64, now: DateTime<Utc>, app_state: &AppState) -> Result<Option<MobileWorker>, DbError> {
    let pool = &app_state.pool;
    let worker: Option<WorkerRow> = query_as("SELECT
            w.id AS worker_id, w.user_id, w.default_warehouse_id,
            u.role, u.username, u.first_name, u.last_name, u.email_address
        FROM workers w JOIN users u ON u.id = w.user_id
        WHERE w.user_id = ?")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    let Some(worker) = worker else { return Ok(None) };

    let open_punch = find_open_punch(user_id, pool).await?;
    let open_shift = match open_punch.as_ref().and_then(|p| p.shift_worker_id) {
        Some(id) => find_assignment(id, pool).await?,
        None => None,
    };
    let (shift, punch) = match (open_shift, open_punch) {
        (Some(shift), punch) => (Some(shift), punch),
        (None, punch) => {
            let next = find_open_assignments(user_id, now, pool).await?.into_iter().next();
            match (punch, &next) {
                (Some(punch), _) => (next, Some(punch)),
                (None, Some(shift)) => {
                    let latest = find_latest_punch_for_assignment(shift.shift_worker_id, pool).await?;
                    (next, latest)
                }
                (None, None) => (None, None),
            }
        }
    };

    let warehouse_id = shift.as_ref().map_or(worker.default_warehouse_id, |s| s.warehouse_id);
    Ok(Some(MobileWorker {
        worker_id: worker.worker_id,
        user_id: worker.user_id,
        default_warehouse_id: worker.default_warehouse_id,
        role: worker.role,
        username: worker.username,
        first_name: worker.first_name,
        last_name: worker.last_name,
        email_address: worker.email_address,
        next_or_current_shift_id: shift.as_ref().map(|s| s.shift_id),
        allowed_early_clock_in_min: Some(early_clock_in_min(app_state, warehouse_id) as i32),
        clock_in: punch.as_ref().map(|p| p.clock_in),
        clock_out: punch.as_ref().and_then(|p| p.clock_out),
        shift_start: shift.as_ref().map(|s| s.start_time),
        shift_end: shift.as_ref().map(|s| s.end_time),
    }))
}

/// Clocks the user in or out at `now`, following the rules in design.md §12. Returns the punch id.
///
/// - IN: needs a shift whose window (start minus `max_early_clock_in_min`, to its end) contains
///   `now`, and no open punch. Clocking in late is allowed.
/// - OUT: closes the open punch, unless `now` is more than `max_early_clock_out_min` before the
///   end of the punch's shift. Clocking out late is allowed.
pub async fn update_worker_timecard(user_id: i64, direction: &str, now: DateTime<Utc>, app_state: &AppState) -> Result<i64, ServiceError> {
    let pool = &app_state.pool;
    let internal = |err: DbError| ServiceError::InternalServerError(err.to_string());
    let open_punch = find_open_punch(user_id, pool).await.map_err(internal)?;

    match direction {
        "IN" => {
            if open_punch.is_some() {
                return Err(ServiceError::BadRequest("User is already clocked in".to_string()));
            }
            let shift = find_open_assignments(user_id, now, pool)
                .await
                .map_err(internal)?
                .into_iter()
                .find(|s| now >= s.start_time - Duration::minutes(early_clock_in_min(app_state, s.warehouse_id)))
                .ok_or_else(|| ServiceError::BadRequest("No shift found".to_string()))?;
            let result = query("INSERT INTO timeclock (user_id, clock_in, shift_worker_id) VALUES (?, ?, ?)")
                .bind(user_id)
                .bind(db_time(now))
                .bind(shift.shift_worker_id)
                .execute(pool)
                .await
                .map_err(|err| internal(err.into()))?;
            Ok(result.last_insert_rowid())
        }
        "OUT" => {
            let punch = open_punch.ok_or_else(|| ServiceError::BadRequest("User is already clocked out".to_string()))?;
            if let Some(id) = punch.shift_worker_id {
                if let Some(shift) = find_assignment(id, pool).await.map_err(internal)? {
                    let earliest = shift.end_time - Duration::minutes(early_clock_out_min(app_state, shift.warehouse_id));
                    if now < earliest {
                        return Err(ServiceError::BadRequest("Clock-out time is too early".to_string()));
                    }
                }
            }
            query("UPDATE timeclock SET clock_out = ? WHERE id = ?")
                .bind(db_time(now))
                .bind(punch.id)
                .execute(pool)
                .await
                .map_err(|err| internal(err.into()))?;
            Ok(punch.id)
        }
        _ => Err(ServiceError::BadRequest(format!("Unknown direction {direction}; use IN or OUT"))),
    }
}

/// The user's shifts that start between 8 hours before `now` and `max_days` days after it.
pub async fn find_worker_shifts(user_id: i64, max_days: i64, now: DateTime<Utc>, pool: &SqlitePool) -> Result<Vec<MobileShift>, DbError> {
    let shifts = query_as("SELECT
            s.id, s.warehouse_id,
            CAST(substr(s.shift_id, 12) AS INTEGER) AS shift_number,
            s.start_time, s.end_time,
            COALESCE(s.created_at, s.start_time) AS created_at,
            COALESCE(s.updated_at, s.start_time) AS updated_at,
            COALESCE(s.created_by, 0) AS created_by,
            COALESCE(s.updated_by, 0) AS updated_by,
            s.active
        FROM shift_workers sw
        JOIN shifts s ON s.id = sw.shift_id
        JOIN workers w ON w.id = sw.worker_id
        WHERE w.user_id = ? AND sw.active AND s.active
          AND datetime(s.start_time) BETWEEN datetime(?, '-8 hours') AND datetime(?, '+' || ? || ' days')
        ORDER BY datetime(s.start_time) ASC")
        .bind(user_id)
        .bind(db_time(now))
        .bind(db_time(now))
        .bind(max_days)
        .fetch_all(pool)
        .await?;
    Ok(shifts)
}

/// The user's punches (including an open one) that start between `start_date` and `end_date`, inclusive.
pub async fn find_worker_timecard(user_id: i64, start_date: NaiveDate, end_date: NaiveDate, pool: &SqlitePool) -> Result<Vec<Timeclock>, DbError> {
    Ok(find_timeclocks(Some(user_id), start_date, end_date + Duration::days(1), true, pool).await?)
}

/// Groups punches by weekday and totals normal and overtime hours (more than 8 hours a day).
pub fn convert_timeclocks_to_timecard(timeclocks: Vec<Timeclock>) -> MobileTimecardDto {
    let (normal_hours, overtime_hours) = if timeclocks.is_empty() {
        (0.0, 0.0)
    } else {
        let sheet = convert_user_punches(timeclocks.clone());
        (sheet.normal_time_worked as f64 / 60.0, sheet.overtime_worked as f64 / 60.0)
    };
    MobileTimecardDto {
        monday: map_timeclocks_to_punch(0, &timeclocks),
        tuesday: map_timeclocks_to_punch(1, &timeclocks),
        wenesday: map_timeclocks_to_punch(2, &timeclocks),
        thursday: map_timeclocks_to_punch(3, &timeclocks),
        friday: map_timeclocks_to_punch(4, &timeclocks),
        saturday: map_timeclocks_to_punch(5, &timeclocks),
        sunday: map_timeclocks_to_punch(6, &timeclocks),
        normal_hours,
        overtime_hours,
    }
}

/// The punches made on weekday `i` (0 = Monday).
pub fn map_timeclocks_to_punch(i: u32, timeclocks: &[Timeclock]) -> Vec<MobilePunchTimeDto> {
    timeclocks
        .iter()
        .filter(|t| t.date.weekday().num_days_from_monday() == i)
        .map(|t| MobilePunchTimeDto {
            clock_in: t.clock_in_time,
            clock_out: t.clock_out_time,
            hours: t.time_worked as f32 / 60.0,
        })
        .collect()
}
