//! Load schedules and worker shift editing (agent_docs/design.md §12 and §13).
//!
//! A shift is a `shifts` row with the code `YYYY-MM-DD-N`; workers are assigned to it through
//! `shift_workers`. Building a shift's load schedule splits every open load expected during
//! the shift into units of work (its pallets; for a shipping load with no pallets yet, its
//! lines) and gives each unit to the worker who is free first, starting no earlier than the
//! load's expected arrival. The result is saved in `schedule_pallets`, replacing the shift's
//! previous schedule.

use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use serde::Serialize;
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{db_time, shift_time_min, AppState, FlowError, FlowResult};
use crate::loads::status::SHIPPING;
use crate::loads::{pallet_minutes, Load};

/// One unit of work given to one worker.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledWork {
    pub id: i64,
    /// `shifts.id`
    pub shift_id: i64,
    /// The worker's assignment to the shift (`shift_workers.id`)
    pub shift_worker_id: i64,
    pub worker_id: i64,
    pub load_id: i64,
    /// The pallet, when the unit is a pallet
    pub pallet_id: Option<i64>,
    pub dock_id: Option<i64>,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
}

/// A worker's part of one load.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignedWorker {
    pub worker_id: i64,
    pub name: String,
    /// How many units (pallets or lines) the worker handles
    pub units: i64,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
}

/// A load during a shift, with the workers scheduled to it.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadSchedule {
    pub load_id: i64,
    pub load_type: String,
    pub status: String,
    pub reference_number: String,
    pub dock_name: Option<String>,
    pub expected_delivery: DateTime<Utc>,
    pub number_of_pallets: i64,
    /// When the work on the load is scheduled to start and end (`None` until scheduled)
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub workers: Vec<AssignedWorker>,
}

/// A shift with its loads.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShiftLoadSchedule {
    pub shift_id: i64,
    /// `YYYY-MM-DD-N`
    pub shift_code: String,
    pub warehouse_id: i64,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    /// How many workers are assigned to the shift
    pub workers: i64,
    pub loads: Vec<LoadSchedule>,
}

#[derive(Debug, FromRow)]
struct Shift {
    id: i64,
    warehouse_id: i64,
    shift_id: String,
    start_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct ShiftWorker {
    id: i64,
    worker_id: i64,
}

/// The shift with this code in the warehouse.
async fn find_shift(warehouse_id: i64, shift_code: &str, conn: &mut SqliteConnection) -> FlowResult<Shift> {
    let shift: Option<Shift> = query_as("SELECT id, warehouse_id, shift_id, start_time, end_time FROM shifts WHERE warehouse_id = ? AND shift_id = ? AND active")
        .bind(warehouse_id)
        .bind(shift_code)
        .fetch_optional(conn)
        .await?;
    shift.ok_or_else(|| FlowError::NotFound(format!("Shift {shift_code} in warehouse {warehouse_id}")))
}

/// Open loads in the warehouse expected during `[start, end)`, earliest first.
async fn find_open_loads_during(warehouse_id: i64, start: DateTime<Utc>, end: DateTime<Utc>, conn: &mut SqliteConnection) -> Result<Vec<Load>, sqlx::Error> {
    query_as("SELECT loads.*,
            (SELECT COUNT(*) FROM pallets p WHERE p.load_id = loads.id) AS number_of_pallets,
            (SELECT d.name FROM docks d WHERE d.id = loads.dock_id) AS dock_name
        FROM loads
        WHERE loads.warehouse_id = ? AND loads.active AND loads.status NOT IN ('COMPLETED', 'CANCELLED')
          AND datetime(loads.expected_delivery) >= datetime(?) AND datetime(loads.expected_delivery) < datetime(?)
        ORDER BY datetime(loads.expected_delivery), loads.id")
        .bind(warehouse_id)
        .bind(db_time(start))
        .bind(db_time(end))
        .fetch_all(conn)
        .await
}

/// The units of work in a load: its pallets, or for a shipping load with none yet, one per line
/// (at least one).
async fn work_units(load: &Load, conn: &mut SqliteConnection) -> Result<Vec<Option<i64>>, sqlx::Error> {
    let load_id = load.id.unwrap_or_default();
    let pallets: Vec<i64> = query_scalar("SELECT id FROM pallets WHERE load_id = ? AND active ORDER BY id")
        .bind(load_id)
        .fetch_all(&mut *conn)
        .await?;
    if !pallets.is_empty() {
        return Ok(pallets.into_iter().map(Some).collect());
    }
    let lines: i64 = if load.load_type == SHIPPING {
        query_scalar("SELECT COUNT(*) FROM load_lines WHERE load_id = ? AND active").bind(load_id).fetch_one(conn).await?
    } else {
        0
    };
    Ok(vec![None; lines.max(1) as usize])
}

/// Builds and saves the load schedule for one shift (see the module docs). Returns the work,
/// in the order it was given out.
pub async fn build_schedule_for_loads(warehouse_id: i64, shift_code: &str, user_id: i64, app_state: &AppState) -> FlowResult<Vec<ScheduledWork>> {
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    let shift = find_shift(warehouse_id, shift_code, &mut trans).await?;
    let workers: Vec<ShiftWorker> = query_as("SELECT id, worker_id FROM shift_workers WHERE shift_id = ? AND active ORDER BY worker_id")
        .bind(shift.id)
        .fetch_all(&mut *trans)
        .await?;
    if workers.is_empty() {
        return Err(FlowError::Invalid(format!("No workers are assigned to shift {shift_code}")));
    }
    let loads = find_open_loads_during(warehouse_id, shift.start_time, shift.end_time, &mut trans).await?;

    query("DELETE FROM schedule_pallets WHERE shift_id = ?").bind(shift.id).execute(&mut *trans).await?;

    let mut free_at = vec![shift.start_time; workers.len()];
    let mut work = Vec::new();
    for load in &loads {
        let minutes = Duration::minutes(pallet_minutes(load, app_state).max(1));
        for pallet_id in work_units(load, &mut trans).await? {
            // The worker free first; ties go to the lowest worker id.
            let (i, _) = free_at.iter().enumerate().min_by_key(|(i, at)| (**at, *i)).expect("at least one worker");
            let start_time = free_at[i].max(load.expected_delivery);
            let end_time = start_time + minutes;
            free_at[i] = end_time;
            let id = sqlx::query_scalar::<_, i64>("INSERT INTO schedule_pallets (shift_id, shift_worker_id, load_id, pallet_id, dock_id, start_time, end_time, created_by, updated_by)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id")
                .bind(shift.id)
                .bind(workers[i].id)
                .bind(load.id)
                .bind(pallet_id)
                .bind(load.dock_id)
                .bind(db_time(start_time))
                .bind(db_time(end_time))
                .bind(user_id)
                .bind(user_id)
                .fetch_one(&mut *trans)
                .await?
                ;
            work.push(ScheduledWork {
                id,
                shift_id: shift.id,
                shift_worker_id: workers[i].id,
                worker_id: workers[i].worker_id,
                load_id: load.id.unwrap_or_default(),
                pallet_id,
                dock_id: load.dock_id,
                start_time,
                end_time,
            });
        }
    }
    trans.commit().await?;
    Ok(work)
}

#[derive(Debug, FromRow)]
struct WorkRow {
    load_id: i64,
    worker_id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    units: i64,
    start_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
}

/// Every shift in the warehouse (0 = all) that starts on `date`, with the loads expected during
/// it and the workers scheduled to each.
pub async fn find_load_schedule(warehouse_id: i64, date: NaiveDate, conn: &mut SqliteConnection) -> FlowResult<Vec<ShiftLoadSchedule>> {
    let shifts: Vec<Shift> = query_as("SELECT id, warehouse_id, shift_id, start_time, end_time FROM shifts
        WHERE (warehouse_id = ? OR ? = 0) AND active AND substr(shift_id, 1, 10) = ?
        ORDER BY warehouse_id, datetime(start_time)")
        .bind(warehouse_id)
        .bind(warehouse_id)
        .bind(date.format("%Y-%m-%d").to_string())
        .fetch_all(&mut *conn)
        .await?;

    let mut schedule = Vec::new();
    for shift in shifts {
        let workers: i64 = query_scalar("SELECT COUNT(*) FROM shift_workers WHERE shift_id = ? AND active")
            .bind(shift.id)
            .fetch_one(&mut *conn)
            .await?;
        let rows: Vec<WorkRow> = query_as("SELECT sp.load_id, sw.worker_id, u.first_name, u.last_name, COUNT(*) AS units,
                MIN(sp.start_time) AS start_time, MAX(sp.end_time) AS end_time
            FROM schedule_pallets sp
            JOIN shift_workers sw ON sw.id = sp.shift_worker_id
            JOIN workers w ON w.id = sw.worker_id
            LEFT JOIN users u ON u.id = w.user_id
            WHERE sp.shift_id = ? AND sp.active
            GROUP BY sp.load_id, sw.worker_id
            ORDER BY sp.load_id, MIN(sp.start_time), sw.worker_id")
            .bind(shift.id)
            .fetch_all(&mut *conn)
            .await?;
        // Loads expected during the shift, plus any scheduled on it that have since moved.
        let loads: Vec<Load> = query_as("SELECT loads.*,
                (SELECT COUNT(*) FROM pallets p WHERE p.load_id = loads.id) AS number_of_pallets,
                (SELECT d.name FROM docks d WHERE d.id = loads.dock_id) AS dock_name
            FROM loads
            WHERE loads.active AND loads.status <> 'CANCELLED' AND (
                (loads.warehouse_id = ? AND datetime(loads.expected_delivery) >= datetime(?) AND datetime(loads.expected_delivery) < datetime(?))
                OR loads.id IN (SELECT load_id FROM schedule_pallets WHERE shift_id = ? AND active))
            ORDER BY datetime(loads.expected_delivery), loads.id")
            .bind(shift.warehouse_id)
            .bind(db_time(shift.start_time))
            .bind(db_time(shift.end_time))
            .bind(shift.id)
            .fetch_all(&mut *conn)
            .await?;

        let loads = loads
            .into_iter()
            .map(|load| {
                let load_id = load.id.unwrap_or_default();
                let workers: Vec<AssignedWorker> = rows
                    .iter()
                    .filter(|row| row.load_id == load_id)
                    .map(|row| AssignedWorker {
                        worker_id: row.worker_id,
                        name: format!("{} {}", row.first_name.clone().unwrap_or_default(), row.last_name.clone().unwrap_or_default()).trim().to_string(),
                        units: row.units,
                        start_time: row.start_time,
                        end_time: row.end_time,
                    })
                    .collect();
                LoadSchedule {
                    load_id,
                    load_type: load.load_type,
                    status: load.status,
                    reference_number: load.reference_number,
                    dock_name: load.dock_name,
                    expected_delivery: load.expected_delivery,
                    number_of_pallets: load.number_of_pallets.unwrap_or_default(),
                    start_time: workers.iter().map(|w| w.start_time).min(),
                    end_time: workers.iter().map(|w| w.end_time).max(),
                    workers,
                }
            })
            .collect();

        schedule.push(ShiftLoadSchedule {
            shift_id: shift.id,
            shift_code: shift.shift_id,
            warehouse_id: shift.warehouse_id,
            start_time: shift.start_time,
            end_time: shift.end_time,
            workers,
            loads,
        });
    }
    Ok(schedule)
}

/// Shift `number` (1-3) on `date`, from the `shift_N_start_time` / `shift_N_end_time` settings.
/// `24:00` is midnight at the end of the day, and a shift that ends at or before its start ends
/// the next day.
pub fn shift_window(app_state: &AppState, warehouse_id: i64, date: NaiveDate, number: i64) -> (DateTime<Utc>, DateTime<Utc>) {
    let defaults = [("08:00", "16:00"), ("16:00", "24:00"), ("24:00", "08:00")];
    let (default_start, default_end) = defaults[(number.clamp(1, 3) - 1) as usize];
    let minutes = |name: String, default: &str| {
        let value = app_state.get_setting_as_string_or_default(warehouse_id, &name, default);
        shift_time_min(&value).or_else(|| shift_time_min(default)).unwrap_or(0)
    };
    let start = minutes(format!("shift_{number}_start_time"), default_start);
    let mut end = minutes(format!("shift_{number}_end_time"), default_end);
    if end <= start {
        end += 24 * 60;
    }
    let midnight = Utc.from_utc_datetime(&date.and_hms_opt(0, 0, 0).expect("midnight"));
    (midnight + Duration::minutes(start), midnight + Duration::minutes(end))
}

/// The `shifts.id` of shift `number` on `date`, created from the settings if it doesn't exist.
async fn ensure_shift(app_state: &AppState, warehouse_id: i64, date: NaiveDate, number: i64, user_id: i64, conn: &mut SqliteConnection) -> Result<i64, sqlx::Error> {
    let code = format!("{}-{number}", date.format("%Y-%m-%d"));
    let (start, end) = shift_window(app_state, warehouse_id, date, number);
    query("INSERT INTO shifts (warehouse_id, shift_id, start_time, end_time, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?)
        ON CONFLICT(warehouse_id, shift_id) DO UPDATE SET active = true")
        .bind(warehouse_id)
        .bind(&code)
        .bind(db_time(start))
        .bind(db_time(end))
        .bind(user_id)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    query_scalar("SELECT id FROM shifts WHERE warehouse_id = ? AND shift_id = ?")
        .bind(warehouse_id)
        .bind(&code)
        .fetch_one(conn)
        .await
}

/// Assigns a worker to shift `number` on `date`, replacing their other shifts in the warehouse
/// that day; `None` takes the day off. Returns the `shifts.id` assigned, if any.
pub async fn assign_worker(
    app_state: &AppState,
    warehouse_id: i64,
    worker_id: i64,
    date: NaiveDate,
    number: Option<i64>,
    user_id: i64,
) -> FlowResult<Option<i64>> {
    if let Some(n) = number {
        if !(1..=3).contains(&n) {
            return Err(FlowError::Invalid(format!("Shift number must be 1, 2 or 3, not {n}")));
        }
    }
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    let warehouse: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)")
        .bind(warehouse_id)
        .fetch_one(&mut *trans)
        .await?;
    if !warehouse {
        return Err(FlowError::Invalid(format!("Unknown warehouse {warehouse_id}")));
    }
    let worker: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM workers WHERE id = ? AND active)")
        .bind(worker_id)
        .fetch_one(&mut *trans)
        .await?;
    if !worker {
        return Err(FlowError::NotFound(format!("Worker {worker_id}")));
    }

    let shift_id = match number {
        Some(n) => Some(ensure_shift(app_state, warehouse_id, date, n, user_id, &mut trans).await?),
        None => None,
    };
    query("UPDATE shift_workers SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP
        WHERE worker_id = ? AND active AND shift_id IS NOT ?
          AND shift_id IN (SELECT id FROM shifts WHERE warehouse_id = ? AND substr(shift_id, 1, 10) = ?)")
        .bind(user_id)
        .bind(worker_id)
        .bind(shift_id)
        .bind(warehouse_id)
        .bind(date.format("%Y-%m-%d").to_string())
        .execute(&mut *trans)
        .await?;
    if let Some(shift_id) = shift_id {
        query("INSERT INTO shift_workers (shift_id, worker_id, created_by, updated_by) VALUES (?, ?, ?, ?)
            ON CONFLICT(shift_id, worker_id) DO UPDATE SET active = true, updated_by = excluded.updated_by, updated_at = CURRENT_TIMESTAMP")
            .bind(shift_id)
            .bind(worker_id)
            .bind(user_id)
            .bind(user_id)
            .execute(&mut *trans)
            .await?;
    }
    trans.commit().await?;
    Ok(shift_id)
}

#[derive(Debug, FromRow)]
struct Assignment {
    warehouse_id: i64,
    worker_id: i64,
    shift_code: String,
}

/// Copies the week starting `from` onto the week starting `to`: each assignment moves by the
/// same number of days and keeps its shift number. Workers who already have a shift on a
/// target day keep it. Returns how many assignments were copied.
pub async fn copy_week(app_state: &AppState, warehouse_id: i64, from: NaiveDate, to: NaiveDate, user_id: i64) -> FlowResult<usize> {
    if from == to {
        return Err(FlowError::Invalid("Copy to a different week".to_string()));
    }
    let offset = to - from;
    let assignments: Vec<Assignment> = query_as("SELECT s.warehouse_id, sw.worker_id, s.shift_id AS shift_code
        FROM shift_workers sw JOIN shifts s ON s.id = sw.shift_id
        JOIN workers w ON w.id = sw.worker_id
        WHERE sw.active AND s.active AND w.active AND (s.warehouse_id = ? OR ? = 0)
          AND substr(s.shift_id, 1, 10) >= ? AND substr(s.shift_id, 1, 10) < ?
        ORDER BY s.shift_id, sw.worker_id")
        .bind(warehouse_id)
        .bind(warehouse_id)
        .bind(from.format("%Y-%m-%d").to_string())
        .bind((from + Duration::days(7)).format("%Y-%m-%d").to_string())
        .fetch_all(&app_state.pool)
        .await?;

    let mut copied = 0;
    for a in assignments {
        let (Some(day), Some(number)) = (
            NaiveDate::parse_from_str(a.shift_code.get(..10).unwrap_or_default(), "%Y-%m-%d").ok(),
            a.shift_code.get(11..).and_then(|n| n.parse::<i64>().ok()),
        ) else {
            continue;
        };
        let target = day + offset;
        let busy: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM shift_workers sw JOIN shifts s ON s.id = sw.shift_id
                WHERE sw.worker_id = ? AND sw.active AND s.active AND s.warehouse_id = ? AND substr(s.shift_id, 1, 10) = ?)")
            .bind(a.worker_id)
            .bind(a.warehouse_id)
            .bind(target.format("%Y-%m-%d").to_string())
            .fetch_one(&app_state.pool)
            .await?;
        if !busy {
            assign_worker(app_state, a.warehouse_id, a.worker_id, target, Some(number), user_id).await?;
            copied += 1;
        }
    }
    Ok(copied)
}
