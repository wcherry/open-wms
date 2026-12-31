//! Dock appointments (agent_docs/design.md §19.1): a dock reserved for a window for one or more
//! loads. Booking sets the loads' dock and expected time; the gate matches an arriving truck to
//! its appointment; the loads' progress moves it on.
//!
//! One question decides whether a dock can be used from A to B, for booking and for the
//! automatic assignment alike (`dock_conflict` and `appointment_overlaps`).

use std::collections::HashMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{db_time, local_to_utc, warehouse_tz, AppState, FlowError, FlowResult};
use crate::exceptions::ExceptionCode;
use crate::loads::Load;

pub mod status {
    pub const BOOKED: &str = "BOOKED";
    pub const ARRIVED: &str = "ARRIVED";
    pub const AT_DOCK: &str = "AT_DOCK";
    pub const DONE: &str = "DONE";
    pub const NO_SHOW: &str = "NO_SHOW";
    pub const CANCELLED: &str = "CANCELLED";
    /// The statuses that hold a dock
    pub const LIVE: &str = "('BOOKED', 'ARRIVED', 'AT_DOCK')";
}

pub const INBOUND: &str = "INBOUND";
pub const OUTBOUND: &str = "OUTBOUND";
pub const BOTH: &str = "BOTH";

/// The direction of a load's work at the dock.
pub fn direction_of(load_type: &str) -> &'static str {
    if load_type == "RECEIVING" { INBOUND } else { OUTBOUND }
}

/// Whether a dock of `dock` direction takes `direction` work.
pub fn takes(dock: &str, direction: &str) -> bool {
    dock == BOTH || dock == direction
}

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

/// A load an appointment covers.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppointmentLoad {
    pub id: i64,
    #[serde(rename = "type")]
    pub load_type: String,
    pub status: String,
    pub reference_number: String,
    pub number_of_pallets: Option<i64>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Appointment {
    pub id: i64,
    pub warehouse_id: i64,
    pub warehouse_name: Option<String>,
    pub dock_id: i64,
    pub dock_name: Option<String>,
    /// INBOUND or OUTBOUND
    pub direction: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub carrier_company_id: Option<i64>,
    pub carrier_name: Option<String>,
    pub vendor_company_id: Option<i64>,
    pub customer_company_id: Option<i64>,
    /// PO, BOL or ASN
    pub reference: Option<String>,
    pub contact_email: Option<String>,
    pub note: Option<String>,
    /// BOOKED, ARRIVED, AT_DOCK, DONE, NO_SHOW or CANCELLED
    pub status: String,
    pub arrived_at: Option<DateTime<Utc>>,
    /// Minutes after the start the truck arrived (negative: early)
    pub arrival_minutes: Option<i64>,
    pub booked_by: i64,
    pub booked_by_name: Option<String>,
    /// Booked in the carrier portal
    pub booked_by_carrier: bool,
    pub created_at: Option<DateTime<Utc>>,
    /// EARLY, ON_TIME or LATE, once arrived
    #[sqlx(skip)]
    pub arrival: Option<String>,
    /// The warehouse's time zone, to show the times in
    #[sqlx(skip)]
    pub time_zone: String,
    #[sqlx(skip)]
    pub loads: Vec<AppointmentLoad>,
}

const SELECT: &str = "SELECT a.id, a.warehouse_id, w.name AS warehouse_name, a.dock_id, d.name AS dock_name, a.direction, a.starts_at, a.ends_at,
    a.carrier_company_id, c.name AS carrier_name, a.vendor_company_id, a.customer_company_id, a.reference, a.contact_email, a.note, a.status,
    a.arrived_at, a.arrival_minutes, a.booked_by, u.first_name || ' ' || u.last_name AS booked_by_name, COALESCE(u.role = 'carrier', false) AS booked_by_carrier,
    a.created_at
    FROM dock_appointments a
    LEFT JOIN warehouses w ON w.id = a.warehouse_id
    LEFT JOIN docks d ON d.id = a.dock_id
    LEFT JOIN companies c ON c.id = a.carrier_company_id
    LEFT JOIN users u ON u.id = a.booked_by";

/// EARLY, ON_TIME or LATE for an arrival `minutes` after the start.
pub fn arrival_class(minutes: i64, grace: i64) -> &'static str {
    if minutes < -grace {
        "EARLY"
    } else if minutes > grace {
        "LATE"
    } else {
        "ON_TIME"
    }
}

async fn fill(conn: &mut SqliteConnection, app: &AppState, mut list: Vec<Appointment>) -> FlowResult<Vec<Appointment>> {
    for a in &mut list {
        a.loads = query_as(
            "SELECT l.id, l.load_type, l.status, l.reference_number, (SELECT COUNT(*) FROM pallets p WHERE p.load_id = l.id) AS number_of_pallets FROM appointment_loads al JOIN loads l ON l.id = al.load_id
             WHERE al.appointment_id = ? ORDER BY l.id",
        )
        .bind(a.id)
        .fetch_all(&mut *conn)
        .await?;
        let grace = app.get_setting_as_i64_or_default(a.warehouse_id, "appointment_grace_min", 15);
        a.arrival = a.arrival_minutes.map(|m| arrival_class(m, grace).to_string());
        a.time_zone = warehouse_tz(app, a.warehouse_id).name().to_string();
    }
    Ok(list)
}

pub async fn find(conn: &mut SqliteConnection, app: &AppState, id: i64) -> FlowResult<Appointment> {
    let a: Option<Appointment> = query_as(sql(format!("{SELECT} WHERE a.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    let a = a.ok_or_else(|| FlowError::NotFound(format!("Appointment {id}")))?;
    Ok(fill(conn, app, vec![a]).await?.remove(0))
}

pub struct ListQuery {
    pub warehouse_id: i64,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub status: Option<String>,
    pub dock_id: Option<i64>,
    /// Only this carrier's
    pub carrier_company_id: Option<i64>,
}

pub async fn list(conn: &mut SqliteConnection, app: &AppState, q: &ListQuery) -> FlowResult<Vec<Appointment>> {
    let rows: Vec<Appointment> = query_as(sql(format!(
        "{SELECT} WHERE (? = 0 OR a.warehouse_id = ?) AND (? IS NULL OR datetime(a.ends_at) > datetime(?)) AND (? IS NULL OR datetime(a.starts_at) < datetime(?))
           AND (? IS NULL OR a.status = ?) AND (? IS NULL OR a.dock_id = ?) AND (? IS NULL OR a.carrier_company_id = ?)
         ORDER BY datetime(a.starts_at), a.dock_id, a.id LIMIT 2000"
    )))
    .bind(q.warehouse_id)
    .bind(q.warehouse_id)
    .bind(q.from.map(db_time))
    .bind(q.from.map(db_time))
    .bind(q.to.map(db_time))
    .bind(q.to.map(db_time))
    .bind(&q.status)
    .bind(&q.status)
    .bind(q.dock_id)
    .bind(q.dock_id)
    .bind(q.carrier_company_id)
    .bind(q.carrier_company_id)
    .fetch_all(&mut *conn)
    .await?;
    fill(conn, app, rows).await
}

// ------------------------------------------------------------------------------ is the dock free

#[derive(Debug, Clone, FromRow)]
pub struct DockRow {
    pub id: i64,
    pub name: String,
    pub warehouse_id: i64,
    pub direction: String,
}

pub async fn docks(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<DockRow>> {
    Ok(query_as("SELECT id, name, warehouse_id, direction FROM docks WHERE warehouse_id = ? AND active ORDER BY id")
        .bind(warehouse_id)
        .fetch_all(&mut *conn)
        .await?)
}

/// A dock's opening window on a local day: none when there are hours and the day has none.
/// `Ok(None)` inside means open around the clock.
async fn opening(conn: &mut SqliteConnection, tz: chrono_tz::Tz, dock_id: i64, day: NaiveDate) -> FlowResult<Result<Option<(DateTime<Utc>, DateTime<Utc>)>, ()>> {
    let rows: Vec<(i64, String, String)> = query_as("SELECT weekday, opens, closes FROM dock_hours WHERE dock_id = ?").bind(dock_id).fetch_all(&mut *conn).await?;
    if rows.is_empty() {
        return Ok(Ok(None));
    }
    let weekday = day.weekday().num_days_from_monday() as i64;
    let Some((_, opens, closes)) = rows.into_iter().find(|r| r.0 == weekday) else { return Ok(Err(())) };
    let (Some(o), Some(c)) = (parse_hhmm(&opens), parse_hhmm(&closes)) else { return Ok(Err(())) };
    let midnight = day.and_hms_opt(0, 0, 0).unwrap();
    let open = local_to_utc(tz, midnight + Duration::minutes(o));
    // Closing at or before opening: the next morning
    let close_min = if c <= o { c + 24 * 60 } else { c };
    let close = local_to_utc(tz, midnight + Duration::minutes(close_min));
    Ok(Ok(Some((open, close))))
}

/// Merges time windows that overlap or touch, in order.
fn merge_windows(mut w: Vec<(DateTime<Utc>, DateTime<Utc>)>) -> Vec<(DateTime<Utc>, DateTime<Utc>)> {
    w.sort();
    let mut out: Vec<(DateTime<Utc>, DateTime<Utc>)> = Vec::new();
    for (s, e) in w {
        match out.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

/// Whether the dock is open for all of `[start, end)`: inside one stretch of opening windows,
/// joining days (a night shift into the next morning, or two days open to midnight). The window
/// of the day before counts, so a booking in the small hours of a closed day is inside the night
/// shift that began the evening before (KI-102). `Ok(true)` when the dock has no hours.
async fn open_through(conn: &mut SqliteConnection, tz: chrono_tz::Tz, dock_id: i64, start: DateTime<Utc>, end: DateTime<Utc>) -> FlowResult<bool> {
    let (first, last) = (start.with_timezone(&tz).date_naive() - Duration::days(1), end.with_timezone(&tz).date_naive());
    let mut windows = Vec::new();
    let mut day = first;
    while day <= last {
        match opening(conn, tz, dock_id, day).await? {
            Ok(None) => return Ok(true),
            Ok(Some(w)) => windows.push(w),
            Err(()) => {}
        }
        day += Duration::days(1);
    }
    Ok(merge_windows(windows).iter().any(|(o, c)| *o <= start && end <= *c))
}

/// `HH:MM` (00:00 to 24:00) as minutes after midnight.
pub fn parse_hhmm(value: &str) -> Option<i64> {
    let (h, m) = value.trim().split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m) || h == 24 && m == 0).then_some(h * 60 + m)
}

/// A live appointment at the dock overlapping `[start, end)`, other than `except`.
pub async fn appointment_overlaps(
    conn: &mut SqliteConnection,
    dock_id: i64,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    except: Option<i64>,
) -> Result<Option<i64>, sqlx::Error> {
    query_scalar(sql(format!(
        "SELECT id FROM dock_appointments WHERE dock_id = ? AND status IN {} AND id IS NOT ?
           AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?) ORDER BY starts_at LIMIT 1",
        status::LIVE
    )))
    .bind(dock_id)
    .bind(except)
    .bind(db_time(end))
    .bind(db_time(start))
    .fetch_optional(&mut *conn)
    .await
}

/// Why the dock can't take `direction` work from `start` to `end`, if it can't: outside its
/// hours, closed, booked by another appointment, or holding a load that has no appointment.
/// `except` and `except_loads` are the appointment being moved and its loads.
pub async fn dock_conflict(
    conn: &mut SqliteConnection,
    app: &AppState,
    dock: &DockRow,
    direction: &str,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    except: Option<i64>,
    except_loads: &[i64],
) -> FlowResult<Option<String>> {
    if !takes(&dock.direction, direction) {
        return Ok(Some(format!("Dock {} is for {} work only", dock.name, dock.direction.to_lowercase())));
    }
    let tz = warehouse_tz(app, dock.warehouse_id);
    let day = start.with_timezone(&tz).date_naive();
    // Open the whole time (perhaps across midnight); else say when it is open that day.
    if !open_through(conn, tz, dock.id, start, end).await? {
        let f = |t: DateTime<Utc>| t.with_timezone(&tz).format("%H:%M").to_string();
        return Ok(Some(match opening(conn, tz, dock.id, day).await? {
            Ok(Some((open, close))) => format!("Dock {} is open {} to {} that day", dock.name, f(open), f(close)),
            _ => format!("Dock {} is closed that day", dock.name),
        }));
    }
    let closure: Option<Option<String>> = query_scalar(
        "SELECT reason FROM dock_closures WHERE active AND warehouse_id = ? AND dock_id IN (0, ?)
           AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?) LIMIT 1",
    )
    .bind(dock.warehouse_id)
    .bind(dock.id)
    .bind(db_time(end))
    .bind(db_time(start))
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(reason) = closure {
        return Ok(Some(format!("Dock {} is closed then{}", dock.name, reason.map(|r| format!(" ({r})")).unwrap_or_default())));
    }
    if let Some(other) = appointment_overlaps(conn, dock.id, start, end, except).await? {
        return Ok(Some(format!("Dock {} is booked then (appointment {other})", dock.name)));
    }
    // Loads on the dock without a live appointment hold it for their dock time
    let loads: Vec<Load> = query_as(sql(format!(
        "SELECT {} FROM loads WHERE loads.dock_id = ? AND loads.active AND loads.status NOT IN ('COMPLETED', 'CANCELLED')
           AND NOT EXISTS (SELECT 1 FROM appointment_loads al JOIN dock_appointments a ON a.id = al.appointment_id
                           WHERE al.load_id = loads.id AND a.status IN {})
           AND datetime(loads.expected_delivery) < datetime(?) AND datetime(loads.expected_delivery) > datetime(?)",
        crate::loads::LOAD_COLUMNS,
        status::LIVE
    )))
    .bind(dock.id)
    .bind(db_time(end))
    .bind(db_time(start - Duration::hours(24)))
    .fetch_all(&mut *conn)
    .await?;
    for l in loads {
        if l.id.is_some_and(|id| except_loads.contains(&id)) {
            continue;
        }
        let l_end = l.expected_delivery + Duration::minutes(crate::loads::dock_minutes(&l, app));
        if l.expected_delivery < end && start < l_end {
            return Ok(Some(format!("Dock {} holds load {} then", dock.name, l.id.unwrap_or_default())));
        }
    }
    Ok(None)
}

/// The warehouse's cap on inbound appointments starting together, if reached.
async fn slot_full(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64, direction: &str, start: DateTime<Utc>, except: Option<i64>) -> FlowResult<Option<String>> {
    let limit = app.get_setting_as_i64_or_default(warehouse_id, "max_inbound_appointments_per_slot", 0);
    if direction != INBOUND || limit <= 0 {
        return Ok(None);
    }
    let n: i64 = query_scalar(sql(format!(
        "SELECT COUNT(*) FROM dock_appointments WHERE warehouse_id = ? AND direction = 'INBOUND' AND status IN {} AND datetime(starts_at) = datetime(?) AND id IS NOT ?",
        status::LIVE
    )))
    .bind(warehouse_id)
    .bind(db_time(start))
    .bind(except)
    .fetch_one(&mut *conn)
    .await?;
    Ok((n >= limit).then(|| format!("The warehouse takes {limit} inbound appointments at a time, and that slot is full")))
}

// ------------------------------------------------------------------------------ availability

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockSlots {
    pub dock_id: i64,
    pub dock_name: String,
    pub direction: String,
    /// Start times that are free for the whole length
    pub slots: Vec<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Availability {
    pub warehouse_id: i64,
    /// The local day
    pub date: NaiveDate,
    pub time_zone: String,
    /// The length asked for
    pub minutes: i64,
    pub slot_minutes: i64,
    pub docks: Vec<DockSlots>,
}

/// Free start times on the slot grid of a local day, per dock taking `direction` work, for a
/// visit of `minutes`; none before `not_before`.
pub async fn availability(
    conn: &mut SqliteConnection,
    app: &AppState,
    warehouse_id: i64,
    day: NaiveDate,
    direction: &str,
    minutes: i64,
    not_before: DateTime<Utc>,
    except: Option<i64>,
    except_loads: &[i64],
) -> FlowResult<Availability> {
    if direction != INBOUND && direction != OUTBOUND {
        return Err(FlowError::Invalid("direction is INBOUND or OUTBOUND".to_string()));
    }
    if !(1..=24 * 60).contains(&minutes) {
        return Err(FlowError::Invalid("minutes is 1 to 1440".to_string()));
    }
    let slot = app.get_setting_as_i64_or_default(warehouse_id, "appointment_slot_min", 30).clamp(5, 240);
    let tz = warehouse_tz(app, warehouse_id);
    let midnight = day.and_hms_opt(0, 0, 0).unwrap();
    let mut out = Vec::new();
    for dock in docks(conn, warehouse_id).await? {
        if !takes(&dock.direction, direction) {
            continue;
        }
        let mut slots = Vec::new();
        let mut m = 0;
        while m < 24 * 60 {
            let start = local_to_utc(tz, midnight + Duration::minutes(m));
            m += slot;
            if start < not_before {
                continue;
            }
            let end = start + Duration::minutes(minutes);
            if dock_conflict(conn, app, &dock, direction, start, end, except, except_loads).await?.is_none()
                && slot_full(conn, app, warehouse_id, direction, start, except).await?.is_none()
            {
                slots.push(start);
            }
        }
        out.push(DockSlots { dock_id: dock.id, dock_name: dock.name, direction: dock.direction, slots });
    }
    Ok(Availability { warehouse_id, date: day, time_zone: tz.name().to_string(), minutes, slot_minutes: slot, docks: out })
}

// ------------------------------------------------------------------------------ booking

/// A booking, by staff or a carrier.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppointmentDto {
    /// Staff only; a carrier's comes from the loads
    #[serde(default)]
    pub warehouse_id: Option<i64>,
    pub load_ids: Vec<i64>,
    pub starts_at: DateTime<Utc>,
    /// None: the first free dock that fits
    #[serde(default)]
    pub dock_id: Option<i64>,
    /// Staff only: the length; default from the loads' dock time
    #[serde(default)]
    pub minutes: Option<i64>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub contact_email: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// A change: another time, dock or length, or other details.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RescheduleDto {
    #[serde(default)]
    pub starts_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub dock_id: Option<i64>,
    /// Staff only
    #[serde(default)]
    pub minutes: Option<i64>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub contact_email: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Who is booking: staff, or a carrier user scoped to their company.
#[derive(Debug, Clone, Copy)]
pub enum Booker {
    Staff(i64),
    Carrier { user_id: i64, company_id: i64 },
}

impl Booker {
    pub fn user_id(self) -> i64 {
        match self {
            Booker::Staff(u) | Booker::Carrier { user_id: u, .. } => u,
        }
    }
    fn company(self) -> Option<i64> {
        match self {
            Booker::Carrier { company_id, .. } => Some(company_id),
            Booker::Staff(_) => None,
        }
    }
}

fn text(v: &Option<String>, max: usize) -> Option<String> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|s| s.chars().take(max).collect())
}

/// The loads to book, checked: open, in one warehouse, one direction, not booked elsewhere, and
/// (for a carrier) theirs (404 otherwise, as if they didn't exist).
pub async fn booking_loads(conn: &mut SqliteConnection, booker: Booker, load_ids: &[i64], except: Option<i64>) -> FlowResult<Vec<Load>> {
    if load_ids.is_empty() || load_ids.len() > 20 {
        return Err(FlowError::Invalid("An appointment covers 1 to 20 loads".to_string()));
    }
    let mut loads: Vec<Load> = Vec::new();
    for id in load_ids {
        let l: Option<Load> = query_as(sql(format!("SELECT {} FROM loads WHERE loads.id = ? AND loads.active", crate::loads::LOAD_COLUMNS))).bind(id).fetch_optional(&mut *conn).await?;
        let l = l.filter(|l| booker.company().is_none_or(|c| l.carrier_company_id == Some(c))).ok_or_else(|| FlowError::NotFound(format!("Load {id}")))?;
        if l.status == "COMPLETED" || l.status == "CANCELLED" {
            return Err(FlowError::Invalid(format!("Load {id} is {}", l.status.to_lowercase())));
        }
        let booked: Option<i64> = query_scalar(sql(format!(
            "SELECT a.id FROM appointment_loads al JOIN dock_appointments a ON a.id = al.appointment_id
             WHERE al.load_id = ? AND a.status IN {} AND a.id IS NOT ? LIMIT 1",
            status::LIVE
        )))
        .bind(id)
        .bind(except)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(a) = booked {
            return Err(FlowError::Conflict(format!("Load {id} already has appointment {a}")));
        }
        if loads.iter().any(|x| x.id == l.id) {
            continue;
        }
        loads.push(l);
    }
    let first = &loads[0];
    if loads.iter().any(|l| l.warehouse_id != first.warehouse_id) {
        return Err(FlowError::Invalid("The loads are at different warehouses".to_string()));
    }
    if loads.iter().any(|l| direction_of(&l.load_type) != direction_of(&first.load_type)) {
        return Err(FlowError::Invalid("Receiving and shipping loads need separate appointments".to_string()));
    }
    Ok(loads)
}

/// The loads' time at the dock, rounded up to whole slots.
pub fn length_for(app: &AppState, loads: &[Load]) -> i64 {
    let warehouse_id = loads.first().map(|l| l.warehouse_id).unwrap_or(0);
    let slot = app.get_setting_as_i64_or_default(warehouse_id, "appointment_slot_min", 30).clamp(5, 240);
    let total: i64 = loads.iter().map(|l| crate::loads::dock_minutes(l, app)).sum();
    (total.max(1) + slot - 1) / slot * slot
}

/// A carrier's booking or change must be inside the booking window and the notice period.
fn carrier_window(app: &AppState, warehouse_id: i64, start: DateTime<Utc>, now: DateTime<Utc>) -> FlowResult<()> {
    let notice = app.get_setting_as_i64_or_default(warehouse_id, "appointment_min_notice_hours", 2);
    let days = app.get_setting_as_i64_or_default(warehouse_id, "appointment_booking_days", 14);
    if start < now + Duration::hours(notice) {
        return Err(FlowError::Conflict(format!("Appointments are booked or changed at least {notice} hours ahead; call the warehouse")));
    }
    if start > now + Duration::days(days) {
        return Err(FlowError::Invalid(format!("Appointments can be booked up to {days} days ahead")));
    }
    Ok(())
}

/// The dock to use: the one asked for if it is free, else the first free one.
async fn choose_dock(
    conn: &mut SqliteConnection,
    app: &AppState,
    warehouse_id: i64,
    asked: Option<i64>,
    direction: &str,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    except: Option<i64>,
    except_loads: &[i64],
) -> FlowResult<DockRow> {
    if let Some(reason) = slot_full(conn, app, warehouse_id, direction, start, except).await? {
        return Err(FlowError::Conflict(reason));
    }
    let all = docks(conn, warehouse_id).await?;
    if let Some(id) = asked {
        let dock = all.into_iter().find(|d| d.id == id).ok_or_else(|| FlowError::Invalid(format!("Dock {id} isn't an active dock of warehouse {warehouse_id}")))?;
        if let Some(reason) = dock_conflict(conn, app, &dock, direction, start, end, except, except_loads).await? {
            return Err(FlowError::Conflict(reason));
        }
        return Ok(dock);
    }
    for dock in all {
        if dock_conflict(conn, app, &dock, direction, start, end, except, except_loads).await?.is_none() {
            return Ok(dock);
        }
    }
    Err(FlowError::Conflict(format!("No {} dock is free then", direction.to_lowercase())))
}

/// Points the loads at the appointment's dock and time, and closes their overdue and no-dock
/// exceptions.
async fn apply_to_loads(conn: &mut SqliteConnection, appointment_id: i64, dock_id: i64, start: DateTime<Utc>, by: i64) -> FlowResult<()> {
    let ids: Vec<i64> = query_scalar("SELECT load_id FROM appointment_loads WHERE appointment_id = ?").bind(appointment_id).fetch_all(&mut *conn).await?;
    for id in ids {
        query("UPDATE loads SET dock_id = ?, expected_delivery = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(dock_id)
            .bind(db_time(start))
            .bind(by)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE code IN (?, ?) AND ref_id = ? AND status = 'NEW' AND active")
            .bind(format!("Booked in appointment {appointment_id}"))
            .bind(by)
            .bind(ExceptionCode::LoadOverdue as i32)
            .bind(ExceptionCode::NoDockAvailable as i32)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

pub async fn book(conn: &mut SqliteConnection, app: &AppState, booker: Booker, dto: &AppointmentDto) -> FlowResult<i64> {
    let loads = booking_loads(conn, booker, &dto.load_ids, None).await?;
    let warehouse_id = loads[0].warehouse_id;
    if let Some(w) = dto.warehouse_id.filter(|w| *w != warehouse_id) {
        return Err(FlowError::Invalid(format!("The loads are at warehouse {warehouse_id}, not {w}")));
    }
    let now = Utc::now();
    let minutes = match (booker, dto.minutes) {
        (Booker::Staff(_), Some(m)) if (5..=24 * 60).contains(&m) => m,
        (Booker::Staff(_), Some(_)) => return Err(FlowError::Invalid("minutes is 5 to 1440".to_string())),
        _ => length_for(app, &loads),
    };
    if matches!(booker, Booker::Carrier { .. }) {
        if app.get_setting_as_string_or_default(warehouse_id, "carrier_booking_enabled", "true") != "true" {
            return Err(FlowError::Invalid("This warehouse doesn't take bookings from carriers; call the warehouse".to_string()));
        }
        carrier_window(app, warehouse_id, dto.starts_at, now)?;
    } else if dto.starts_at < now - Duration::days(1) {
        return Err(FlowError::Invalid("An appointment can't start more than a day ago".to_string()));
    }
    let contact = text(&dto.contact_email, 256);
    if contact.as_deref().is_some_and(|e| !crate::notifications::is_email(e)) {
        return Err(FlowError::Invalid("The contact email isn't an email address".to_string()));
    }
    let direction = direction_of(&loads[0].load_type);
    let end = dto.starts_at + Duration::minutes(minutes);
    let load_ids: Vec<i64> = loads.iter().filter_map(|l| l.id).collect();
    let dock = choose_dock(conn, app, warehouse_id, dto.dock_id, direction, dto.starts_at, end, None, &load_ids).await?;
    let carrier = booker.company().or_else(|| loads.iter().find_map(|l| l.carrier_company_id));
    let reference = text(&dto.reference, 64).or_else(|| Some(loads[0].reference_number.clone()).filter(|r| !r.is_empty()));
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO dock_appointments (warehouse_id, dock_id, direction, starts_at, ends_at, carrier_company_id, reference, contact_email, note, status, booked_by, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'BOOKED', ?, ?) RETURNING id",
    )
    .bind(warehouse_id)
    .bind(dock.id)
    .bind(direction)
    .bind(db_time(dto.starts_at))
    .bind(db_time(end))
    .bind(carrier)
    .bind(reference)
    .bind(contact)
    .bind(text(&dto.note, 512))
    .bind(booker.user_id())
    .bind(booker.user_id())
    .fetch_one(&mut *conn)
    .await?
    ;
    for l in &load_ids {
        query("INSERT INTO appointment_loads (appointment_id, load_id) VALUES (?, ?)").bind(id).bind(l).execute(&mut *conn).await?;
    }
    apply_to_loads(conn, id, dock.id, dto.starts_at, booker.user_id()).await?;
    Ok(id)
}

/// The appointment, if the booker may change it: staff any, a carrier only their company's.
async fn owned(conn: &mut SqliteConnection, app: &AppState, booker: Booker, id: i64) -> FlowResult<Appointment> {
    let a = find(conn, app, id).await?;
    if booker.company().is_some_and(|c| a.carrier_company_id != Some(c)) {
        return Err(FlowError::NotFound(format!("Appointment {id}")));
    }
    Ok(a)
}

pub async fn reschedule(conn: &mut SqliteConnection, app: &AppState, booker: Booker, id: i64, dto: &RescheduleDto) -> FlowResult<Appointment> {
    let a = owned(conn, app, booker, id).await?;
    if a.status != status::BOOKED {
        return Err(FlowError::Conflict(format!("Appointment {id} is {}; only a booked one can change", a.status.to_lowercase())));
    }
    let now = Utc::now();
    let start = dto.starts_at.unwrap_or(a.starts_at);
    let minutes = match (booker, dto.minutes) {
        (Booker::Staff(_), Some(m)) if (5..=24 * 60).contains(&m) => m,
        (Booker::Staff(_), Some(_)) => return Err(FlowError::Invalid("minutes is 5 to 1440".to_string())),
        _ => (a.ends_at - a.starts_at).num_minutes(),
    };
    let moved = start != a.starts_at || dto.dock_id.is_some_and(|d| d != a.dock_id) || minutes != (a.ends_at - a.starts_at).num_minutes();
    if let Booker::Carrier { .. } = booker {
        // Inside the notice period the booking is fixed; call the warehouse
        carrier_window(app, a.warehouse_id, a.starts_at, now).map_err(|_| {
            FlowError::Conflict(format!(
                "Appointment {id} starts within {} hours; call the warehouse to change it",
                app.get_setting_as_i64_or_default(a.warehouse_id, "appointment_min_notice_hours", 2)
            ))
        })?;
        if moved {
            carrier_window(app, a.warehouse_id, start, now)?;
        }
    }
    let load_ids: Vec<i64> = a.loads.iter().map(|l| l.id).collect();
    let end = start + Duration::minutes(minutes);
    let dock_id = if moved {
        choose_dock(conn, app, a.warehouse_id, Some(dto.dock_id.unwrap_or(a.dock_id)), &a.direction, start, end, Some(id), &load_ids).await?.id
    } else {
        a.dock_id
    };
    let contact = text(&dto.contact_email, 256).or(a.contact_email.clone());
    if contact.as_deref().is_some_and(|e| !crate::notifications::is_email(e)) {
        return Err(FlowError::Invalid("The contact email isn't an email address".to_string()));
    }
    query(
        "UPDATE dock_appointments SET dock_id = ?, starts_at = ?, ends_at = ?, reference = ?, contact_email = ?, note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?",
    )
    .bind(dock_id)
    .bind(db_time(start))
    .bind(db_time(end))
    .bind(text(&dto.reference, 64).or(a.reference.clone()))
    .bind(contact)
    .bind(text(&dto.note, 512).or(a.note.clone()))
    .bind(booker.user_id())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    apply_to_loads(conn, id, dock_id, start, booker.user_id()).await?;
    find(conn, app, id).await
}

pub async fn cancel(conn: &mut SqliteConnection, app: &AppState, booker: Booker, id: i64) -> FlowResult<Appointment> {
    let a = owned(conn, app, booker, id).await?;
    if a.status != status::BOOKED && a.status != status::ARRIVED {
        return Err(FlowError::Conflict(format!("Appointment {id} is {}", a.status.to_lowercase())));
    }
    if let Booker::Carrier { .. } = booker {
        carrier_window(app, a.warehouse_id, a.starts_at, Utc::now()).map_err(|_| {
            FlowError::Conflict(format!("Appointment {id} starts soon; call the warehouse to cancel it"))
        })?;
    }
    set_status(conn, id, status::CANCELLED, booker.user_id()).await?;
    find(conn, app, id).await
}

pub async fn set_status(conn: &mut SqliteConnection, id: i64, to: &str, by: i64) -> Result<(), sqlx::Error> {
    query("UPDATE dock_appointments SET status = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(to).bind(by).bind(id).execute(&mut *conn).await?;
    Ok(())
}

// ------------------------------------------------------------------------------ arrival and progress

/// What the gate learned about the truck's appointment.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Arrival {
    pub appointment_id: Option<i64>,
    /// EARLY, ON_TIME, LATE, or UNSCHEDULED (no appointment)
    pub arrival: String,
    pub minutes: Option<i64>,
    pub starts_at: Option<DateTime<Utc>>,
    pub dock_name: Option<String>,
    /// The appointment's loads (to add to the visit)
    pub load_ids: Vec<i64>,
}

/// Matches an arriving truck to a booked appointment, by its loads, then the reference on its
/// paperwork, then its carrier's appointment nearest now (within 12 hours), and marks it arrived.
pub async fn arrive(
    conn: &mut SqliteConnection,
    app: &AppState,
    warehouse_id: i64,
    load_ids: &[i64],
    references: &[String],
    carrier: Option<i64>,
    by: i64,
) -> FlowResult<Arrival> {
    let now = Utc::now();
    let mut found: Option<i64> = None;
    for l in load_ids {
        found = query_scalar(
            "SELECT a.id FROM appointment_loads al JOIN dock_appointments a ON a.id = al.appointment_id
             WHERE al.load_id = ? AND a.warehouse_id = ? AND a.status = 'BOOKED' ORDER BY a.starts_at LIMIT 1",
        )
        .bind(l)
        .bind(warehouse_id)
        .fetch_optional(&mut *conn)
        .await?;
        if found.is_some() {
            break;
        }
    }
    for r in references.iter().map(|r| r.trim()).filter(|r| !r.is_empty()) {
        if found.is_some() {
            break;
        }
        found = query_scalar("SELECT id FROM dock_appointments WHERE warehouse_id = ? AND status = 'BOOKED' AND reference = ? ORDER BY starts_at LIMIT 1")
            .bind(warehouse_id)
            .bind(r)
            .fetch_optional(&mut *conn)
            .await?;
    }
    if let (None, Some(c)) = (found, carrier) {
        found = query_scalar(
            "SELECT id FROM dock_appointments WHERE warehouse_id = ? AND status = 'BOOKED' AND carrier_company_id = ?
               AND datetime(starts_at) BETWEEN datetime(?) AND datetime(?)
             ORDER BY abs(julianday(starts_at) - julianday(?)) LIMIT 1",
        )
        .bind(warehouse_id)
        .bind(c)
        .bind(db_time(now - Duration::hours(12)))
        .bind(db_time(now + Duration::hours(12)))
        .bind(db_time(now))
        .fetch_optional(&mut *conn)
        .await?;
    }
    let Some(id) = found else {
        return Ok(Arrival { appointment_id: None, arrival: "UNSCHEDULED".to_string(), minutes: None, starts_at: None, dock_name: None, load_ids: vec![] });
    };
    let a = find(conn, app, id).await?;
    let minutes = (now - a.starts_at).num_minutes();
    query("UPDATE dock_appointments SET status = 'ARRIVED', arrived_at = ?, arrival_minutes = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(db_time(now))
        .bind(minutes)
        .bind(by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    close_no_show(conn, id, "The truck arrived").await?;
    let grace = app.get_setting_as_i64_or_default(warehouse_id, "appointment_grace_min", 15);
    Ok(Arrival {
        appointment_id: Some(id),
        arrival: arrival_class(minutes, grace).to_string(),
        minutes: Some(minutes),
        starts_at: Some(a.starts_at),
        dock_name: a.dock_name,
        load_ids: a.loads.iter().map(|l| l.id).collect(),
    })
}

pub async fn close_no_show(conn: &mut SqliteConnection, id: i64, note: &str) -> Result<(), sqlx::Error> {
    query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_at = CURRENT_TIMESTAMP WHERE code = ? AND ref_id = ? AND status = 'NEW' AND active")
        .bind(note)
        .bind(ExceptionCode::AppointmentNoShow as i32)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A load moved on: at the dock moves its appointment AT_DOCK (arriving it if the gate didn't);
/// once all its loads are finished the appointment is DONE (CANCELLED if none completed).
pub async fn on_load_status(conn: &mut SqliteConnection, load_id: i64, to: &str, by: i64) -> Result<(), sqlx::Error> {
    let ids: Vec<i64> = query_scalar(sql(format!(
        "SELECT a.id FROM appointment_loads al JOIN dock_appointments a ON a.id = al.appointment_id WHERE al.load_id = ? AND a.status IN {}",
        status::LIVE
    )))
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;
    for id in ids {
        match to {
            "AT_DOCK" | "UNLOADING" | "LOADING" => {
                let (starts_at, arrived_at): (DateTime<Utc>, Option<DateTime<Utc>>) =
                    query_as("SELECT starts_at, arrived_at FROM dock_appointments WHERE id = ?").bind(id).fetch_one(&mut *conn).await?;
                if arrived_at.is_none() {
                    let now = Utc::now();
                    query("UPDATE dock_appointments SET arrived_at = ?, arrival_minutes = ? WHERE id = ?")
                        .bind(db_time(now))
                        .bind((now - starts_at).num_minutes())
                        .bind(id)
                        .execute(&mut *conn)
                        .await?;
                    close_no_show(conn, id, "The load reached its dock").await?;
                }
                set_status(conn, id, status::AT_DOCK, by).await?;
            }
            "COMPLETED" | "CANCELLED" => {
                let (open, completed): (i64, i64) = query_as(
                    "SELECT SUM(l.status NOT IN ('COMPLETED', 'CANCELLED')), SUM(l.status = 'COMPLETED')
                     FROM appointment_loads al JOIN loads l ON l.id = al.load_id WHERE al.appointment_id = ?",
                )
                .bind(id)
                .fetch_one(&mut *conn)
                .await?;
                if open == 0 {
                    set_status(conn, id, if completed > 0 { status::DONE } else { status::CANCELLED }, by).await?;
                    close_no_show(conn, id, "Its loads are finished").await?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Booked appointments whose truck hasn't come `appointment_no_show_min` after the start:
/// (warehouse, id, message).
pub async fn no_shows(conn: &mut SqliteConnection, app: &AppState) -> Result<Vec<(i64, i64, String)>, sqlx::Error> {
    let rows: Vec<(i64, i64, DateTime<Utc>, Option<String>, Option<String>)> = query_as(
        "SELECT a.warehouse_id, a.id, a.starts_at, c.name, d.name FROM dock_appointments a
         LEFT JOIN companies c ON c.id = a.carrier_company_id LEFT JOIN docks d ON d.id = a.dock_id
         WHERE a.status = 'BOOKED' AND datetime(a.starts_at) < datetime('now')",
    )
    .fetch_all(&mut *conn)
    .await?;
    let now = Utc::now();
    Ok(rows
        .into_iter()
        .filter(|r| now - r.2 >= Duration::minutes(app.get_setting_as_i64_or_default(r.0, "appointment_no_show_min", 120)))
        .map(|(w, id, start, carrier, dock)| {
            let tz = warehouse_tz(app, w);
            let at = start.with_timezone(&tz).format("%Y-%m-%d %H:%M");
            (w, id, format!("{} didn't arrive for appointment {id} at {at}{}", carrier.unwrap_or_else(|| "The truck".to_string()), dock.map(|d| format!(" (dock {d})")).unwrap_or_default()))
        })
        .collect())
}

// ------------------------------------------------------------------------------ email and events

/// The carrier's active users' email addresses.
pub async fn carrier_emails(conn: &mut SqliteConnection, company_id: i64) -> Result<Vec<String>, sqlx::Error> {
    query_scalar("SELECT email_address FROM users WHERE company_id = ? AND role = 'carrier' AND active ORDER BY id").bind(company_id).fetch_all(&mut *conn).await
}

/// The lines of an email about the appointment.
pub fn describe(a: &Appointment) -> String {
    let tz = crate::common::parse_time_zone(&a.time_zone).unwrap_or(chrono_tz::UTC);
    let f = |t: DateTime<Utc>| t.with_timezone(&tz).format("%a %Y-%m-%d %H:%M").to_string();
    let loads: Vec<String> = a.loads.iter().map(|l| format!("{} ({})", l.reference_number, l.id)).collect();
    format!(
        "Appointment {}: {} to {} {} at {}, dock {}.\nLoads: {}\nReference: {}\nStatus: {}\n",
        a.id,
        f(a.starts_at),
        a.ends_at.with_timezone(&tz).format("%H:%M"),
        a.time_zone,
        a.warehouse_name.clone().unwrap_or_default(),
        a.dock_name.clone().unwrap_or_default(),
        loads.join(", "),
        a.reference.clone().unwrap_or_default(),
        a.status.to_lowercase().replace('_', " "),
    )
}

/// Emails the carrier's users (and the booking's contact) about a change, after the commit.
/// Without SMTP, or with nobody to tell, nothing is sent; failures are logged.
pub fn tell_carrier(app: &AppState, a: &Appointment, what: &str) {
    if app.config.smtp_url.is_none() {
        return;
    }
    let app = app.clone();
    let a = a.clone();
    let what = what.to_string();
    tokio::spawn(async move {
        let mut to: Vec<String> = Vec::new();
        if let Some(c) = a.carrier_company_id {
            if let Ok(mut conn) = app.pool.acquire().await {
                to = carrier_emails(&mut conn, c).await.unwrap_or_default();
            }
        }
        if let Some(e) = &a.contact_email {
            if !to.iter().any(|x| x.eq_ignore_ascii_case(e)) {
                to.push(e.clone());
            }
        }
        let subject = format!("Dock appointment {} {what}", a.id);
        for address in to {
            if let Err(e) = crate::notifications::send_email(&app, &address, &subject, describe(&a)).await {
                log::warn!("Appointment {} email to a carrier user failed: {e}", a.id);
            }
        }
    });
}

pub fn event_data(a: &Appointment) -> serde_json::Value {
    serde_json::json!({
        "schemaVersion": 1, "appointmentId": a.id, "warehouseId": a.warehouse_id, "dockId": a.dock_id, "direction": a.direction,
        "startsAt": a.starts_at, "endsAt": a.ends_at, "status": a.status, "carrierCompanyId": a.carrier_company_id,
        "reference": a.reference, "loadIds": a.loads.iter().map(|l| l.id).collect::<Vec<_>>(),
        "arrivedAt": a.arrived_at, "arrivalMinutes": a.arrival_minutes, "arrival": a.arrival, "bookedByCarrier": a.booked_by_carrier,
    })
}

// ------------------------------------------------------------------------------ reports

#[derive(Debug, Clone, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OnTimeRow {
    pub key: String,
    pub label: String,
    pub appointments: i64,
    pub early: i64,
    pub on_time: i64,
    pub late: i64,
    pub no_show: i64,
    /// Early or on time, of those that came or didn't (cancelled left out), percent
    pub on_time_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OnTimeReport {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// carrier, vendor or week
    pub group_by: String,
    pub rows: Vec<OnTimeRow>,
    pub total: OnTimeRow,
}

/// Arrivals against appointments that started in `[from, to]` (UTC days), by carrier, vendor or
/// week (Monday).
pub async fn on_time(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64, from: NaiveDate, to: NaiveDate, group_by: &str) -> FlowResult<OnTimeReport> {
    if !matches!(group_by, "carrier" | "vendor" | "week") {
        return Err(FlowError::Invalid("groupBy is carrier, vendor or week".to_string()));
    }
    if to < from || (to - from).num_days() > 366 {
        return Err(FlowError::Invalid("Ask for up to a year, from before to".to_string()));
    }
    let rows: Vec<(i64, DateTime<Utc>, String, Option<i64>, Option<i64>, Option<String>, Option<String>)> = query_as(
        "SELECT a.warehouse_id, a.starts_at, a.status, a.arrival_minutes, CASE WHEN ? = 'vendor' THEN a.vendor ELSE a.carrier_company_id END,
            (SELECT name FROM companies WHERE id = a.carrier_company_id), (SELECT name FROM companies WHERE id = a.vendor)
         FROM (SELECT x.*, COALESCE(x.vendor_company_id,
                 (SELECT l.vendor_company_id FROM appointment_loads al JOIN loads l ON l.id = al.load_id
                   WHERE al.appointment_id = x.id AND l.vendor_company_id IS NOT NULL ORDER BY l.id LIMIT 1)) AS vendor
               FROM dock_appointments x) a
         WHERE (? = 0 OR a.warehouse_id = ?) AND date(a.starts_at) BETWEEN ? AND ? AND a.status <> 'CANCELLED'",
    )
    .bind(group_by)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(from.to_string())
    .bind(to.to_string())
    .fetch_all(&mut *conn)
    .await?;
    let mut groups: HashMap<String, OnTimeRow> = HashMap::new();
    let mut total = OnTimeRow { key: "total".to_string(), label: "Total".to_string(), ..Default::default() };
    for (w, start, st, minutes, company, carrier_name, vendor_name) in rows {
        let (key, label) = match group_by {
            "week" => {
                let monday = start.date_naive() - Duration::days(start.date_naive().weekday().num_days_from_monday() as i64);
                (monday.to_string(), format!("Week of {monday}"))
            }
            "vendor" => (company.map(|c| c.to_string()).unwrap_or_default(), vendor_name.unwrap_or_else(|| "No vendor".to_string())),
            _ => (company.map(|c| c.to_string()).unwrap_or_default(), carrier_name.unwrap_or_else(|| "No carrier".to_string())),
        };
        let row = groups.entry(key.clone()).or_insert_with(|| OnTimeRow { key, label, ..Default::default() });
        let grace = app.get_setting_as_i64_or_default(w, "appointment_grace_min", 15);
        for r in [&mut *row, &mut total] {
            match (st.as_str(), minutes) {
                ("NO_SHOW", _) => r.no_show += 1,
                (_, Some(m)) => match arrival_class(m, grace) {
                    "EARLY" => r.early += 1,
                    "LATE" => r.late += 1,
                    _ => r.on_time += 1,
                },
                _ => {}
            }
            r.appointments += 1;
        }
    }
    let pct = |r: &mut OnTimeRow| {
        let came = r.early + r.on_time + r.late + r.no_show;
        r.on_time_pct = (came > 0).then(|| ((r.early + r.on_time) as f64 * 1000.0 / came as f64).round() / 10.0);
    };
    let mut rows: Vec<OnTimeRow> = groups.into_values().collect();
    rows.iter_mut().for_each(pct);
    pct(&mut total);
    rows.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(OnTimeReport { from, to, group_by: group_by.to_string(), rows, total })
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockDayUse {
    pub dock_id: i64,
    pub dock_name: String,
    /// The local day
    pub date: NaiveDate,
    pub open_hours: f64,
    pub booked_hours: f64,
    /// Booked ÷ open, percent; none when closed all day
    pub utilization: Option<f64>,
}

/// Booked hours against open hours per dock and local day. Closures (the dock's own and the
/// warehouse's) are taken off the open hours (KI-102).
pub async fn dock_utilization(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64, from: NaiveDate, to: NaiveDate) -> FlowResult<Vec<DockDayUse>> {
    if to < from || (to - from).num_days() > 62 {
        return Err(FlowError::Invalid("Ask for up to two months, from before to".to_string()));
    }
    let tz = warehouse_tz(app, warehouse_id);
    let mut out = Vec::new();
    for dock in docks(conn, warehouse_id).await? {
        let mut day = from;
        while day <= to {
            let midnight = day.and_hms_opt(0, 0, 0).unwrap();
            let (d_start, d_end) = (local_to_utc(tz, midnight), local_to_utc(tz, midnight + Duration::days(1)));
            let (open_start, open_end) = match opening(conn, tz, dock.id, day).await? {
                Ok(None) => (d_start, d_end),
                Ok(Some(w)) => w,
                Err(()) => (d_start, d_start),
            };
            let booked: Vec<(DateTime<Utc>, DateTime<Utc>)> = query_as(
                "SELECT starts_at, ends_at FROM dock_appointments WHERE dock_id = ? AND status <> 'CANCELLED' AND status <> 'NO_SHOW'
                   AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)",
            )
            .bind(dock.id)
            .bind(db_time(open_end))
            .bind(db_time(open_start))
            .fetch_all(&mut *conn)
            .await?;
            let seconds: i64 = booked.iter().map(|(s, e)| ((*e).min(open_end) - (*s).max(open_start)).num_seconds().max(0)).sum();
            let closures: Vec<(DateTime<Utc>, DateTime<Utc>)> = query_as(
                "SELECT starts_at, ends_at FROM dock_closures WHERE active AND warehouse_id = ? AND dock_id IN (0, ?)
                   AND datetime(starts_at) < datetime(?) AND datetime(ends_at) > datetime(?)",
            )
            .bind(warehouse_id)
            .bind(dock.id)
            .bind(db_time(open_end))
            .bind(db_time(open_start))
            .fetch_all(&mut *conn)
            .await?;
            let closed: i64 = merge_windows(closures.into_iter().map(|(s, e)| (s.max(open_start), e.min(open_end))).filter(|(s, e)| s < e).collect())
                .iter()
                .map(|(s, e)| (*e - *s).num_seconds())
                .sum();
            let open = ((open_end - open_start).num_seconds() - closed).max(0) as f64 / 3600.0;
            let booked_h = seconds as f64 / 3600.0;
            out.push(DockDayUse {
                dock_id: dock.id,
                dock_name: dock.name.clone(),
                date: day,
                open_hours: (open * 100.0).round() / 100.0,
                booked_hours: (booked_h * 100.0).round() / 100.0,
                utilization: (open > 0.0).then(|| (booked_h / open * 1000.0).round() / 10.0),
            });
            day += Duration::days(1);
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------------------ dock settings

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockHours {
    /// 0 = Monday
    pub weekday: i64,
    /// HH:MM, local time
    pub opens: String,
    /// HH:MM; at or before `opens` means the next morning
    pub closes: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockSettings {
    pub dock_id: i64,
    pub name: String,
    pub direction: String,
    /// None: open around the clock; a weekday missing is closed
    pub hours: Vec<DockHours>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockClosure {
    pub id: i64,
    pub warehouse_id: i64,
    /// 0: every dock
    pub dock_id: i64,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WarehouseDockSettings {
    pub warehouse_id: i64,
    pub time_zone: String,
    pub docks: Vec<DockSettings>,
    /// Closures not yet over
    pub closures: Vec<DockClosure>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockSettingsDto {
    /// INBOUND, OUTBOUND or BOTH
    pub direction: String,
    /// Empty: open around the clock
    pub hours: Vec<DockHours>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockClosureDto {
    /// 0 or none: every dock of the warehouse
    #[serde(default)]
    pub dock_id: Option<i64>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    #[serde(default)]
    pub reason: Option<String>,
}

pub async fn dock_settings(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64) -> FlowResult<WarehouseDockSettings> {
    let mut out = Vec::new();
    for d in docks(conn, warehouse_id).await? {
        let hours: Vec<DockHours> = query_as("SELECT weekday, opens, closes FROM dock_hours WHERE dock_id = ? ORDER BY weekday").bind(d.id).fetch_all(&mut *conn).await?;
        out.push(DockSettings { dock_id: d.id, name: d.name, direction: d.direction, hours });
    }
    let closures: Vec<DockClosure> = query_as(
        "SELECT id, warehouse_id, dock_id, starts_at, ends_at, reason FROM dock_closures WHERE warehouse_id = ? AND active AND datetime(ends_at) > datetime('now') ORDER BY starts_at",
    )
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(WarehouseDockSettings { warehouse_id, time_zone: warehouse_tz(app, warehouse_id).name().to_string(), docks: out, closures })
}

pub async fn set_dock_settings(conn: &mut SqliteConnection, dock_id: i64, dto: &DockSettingsDto, by: i64) -> FlowResult<i64> {
    let warehouse_id: Option<i64> = query_scalar("SELECT warehouse_id FROM docks WHERE id = ? AND active").bind(dock_id).fetch_optional(&mut *conn).await?;
    let warehouse_id = warehouse_id.ok_or_else(|| FlowError::NotFound(format!("Dock {dock_id}")))?;
    let direction = dto.direction.trim().to_uppercase();
    if ![INBOUND, OUTBOUND, BOTH].contains(&direction.as_str()) {
        return Err(FlowError::Invalid("direction is INBOUND, OUTBOUND or BOTH".to_string()));
    }
    let mut seen = [false; 7];
    for h in &dto.hours {
        if !(0..7).contains(&h.weekday) || std::mem::replace(&mut seen[h.weekday as usize], true) {
            return Err(FlowError::Invalid("Give each weekday (0 = Monday to 6) at most once".to_string()));
        }
        if parse_hhmm(&h.opens).is_none() || parse_hhmm(&h.closes).is_none() || parse_hhmm(&h.opens) == Some(24 * 60) {
            return Err(FlowError::Invalid(format!("Opening hours are HH:MM, such as 06:00 and 22:00 (got {} to {})", h.opens, h.closes)));
        }
    }
    query("UPDATE docks SET direction = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(&direction).bind(by).bind(dock_id).execute(&mut *conn).await?;
    query("DELETE FROM dock_hours WHERE dock_id = ?").bind(dock_id).execute(&mut *conn).await?;
    for h in &dto.hours {
        query("INSERT INTO dock_hours (dock_id, weekday, opens, closes) VALUES (?, ?, ?, ?)")
            .bind(dock_id)
            .bind(h.weekday)
            .bind(h.opens.trim())
            .bind(h.closes.trim())
            .execute(&mut *conn)
            .await?;
    }
    Ok(warehouse_id)
}

pub async fn add_closure(conn: &mut SqliteConnection, warehouse_id: i64, dto: &DockClosureDto, by: i64) -> FlowResult<i64> {
    if dto.ends_at <= dto.starts_at {
        return Err(FlowError::Invalid("A closure ends after it starts".to_string()));
    }
    let dock_id = dto.dock_id.unwrap_or(0);
    if dock_id != 0 {
        let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM docks WHERE id = ? AND warehouse_id = ? AND active)").bind(dock_id).bind(warehouse_id).fetch_one(&mut *conn).await?;
        if !ok {
            return Err(FlowError::Invalid(format!("Dock {dock_id} isn't an active dock of warehouse {warehouse_id}")));
        }
    }
    Ok(sqlx::query_scalar::<_, i64>("INSERT INTO dock_closures (warehouse_id, dock_id, starts_at, ends_at, reason, created_by) VALUES (?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(warehouse_id)
        .bind(dock_id)
        .bind(db_time(dto.starts_at))
        .bind(db_time(dto.ends_at))
        .bind(text(&dto.reason, 256))
        .bind(by)
        .fetch_one(&mut *conn)
        .await?
        )
}

/// The local day `date` (YYYY-MM-DD) in the warehouse, or today there.
pub fn local_day(app: &AppState, warehouse_id: i64, date: Option<&str>) -> FlowResult<NaiveDate> {
    match date.map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| FlowError::Invalid("date is YYYY-MM-DD".to_string())),
        None => Ok(Utc::now().with_timezone(&warehouse_tz(app, warehouse_id)).date_naive()),
    }
}

/// The start and end of a local day as UTC.
pub fn day_bounds(app: &AppState, warehouse_id: i64, day: NaiveDate) -> (DateTime<Utc>, DateTime<Utc>) {
    let tz = warehouse_tz(app, warehouse_id);
    let m = day.and_time(NaiveTime::MIN);
    (local_to_utc(tz, m), local_to_utc(tz, m + Duration::days(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_and_arrivals() {
        assert_eq!(parse_hhmm("06:30"), Some(390));
        assert_eq!(parse_hhmm("24:00"), Some(1440));
        assert_eq!(parse_hhmm("24:30"), None);
        assert_eq!(parse_hhmm("6:30"), None);
        assert_eq!(arrival_class(-20, 15), "EARLY");
        assert_eq!(arrival_class(-15, 15), "ON_TIME");
        assert_eq!(arrival_class(15, 15), "ON_TIME");
        assert_eq!(arrival_class(16, 15), "LATE");
        assert!(takes(BOTH, INBOUND) && takes(INBOUND, INBOUND) && !takes(OUTBOUND, INBOUND));
        assert_eq!(direction_of("RECEIVING"), INBOUND);
        assert_eq!(direction_of("SHIPPING"), OUTBOUND);
    }
}
