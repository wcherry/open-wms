//! Yard management (agent_docs/design.md §19.3): trailers on site, at a yard spot or a dock, from
//! the gate visit that brought them to the one that took them; yard moves as YARD_MOVE tasks; dwell
//! and detention.
//!
//! - The gate calls [`arrive`] (and [`hook`]) at check-in and [`depart_for_visit`] at check-out.
//! - [`create_move`] makes a YARD_MOVE task; the jockey claims it from the handheld and
//!   [`confirm_move`] puts the trailer at its destination. Arriving at a dock moves the trailer's
//!   loads there and AT_DOCK ([`after_move`]).
//! - [`on_load_status`] keeps a trailer's state (EMPTY, LOADED, PARTIAL) in step with its loads.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::ExceptionCode;
use crate::storage::validate_map_position;
use crate::tasks::floor::{self, kind};

pub mod spot_type {
    pub const PARKING: &str = "PARKING";
    pub const STAGING: &str = "STAGING";
    pub const DROP: &str = "DROP";
    pub const ALL: [&str; 3] = [PARKING, STAGING, DROP];
}

pub mod state {
    pub const EMPTY: &str = "EMPTY";
    pub const LOADED: &str = "LOADED";
    pub const PARTIAL: &str = "PARTIAL";
    pub const ALL: [&str; 3] = [EMPTY, LOADED, PARTIAL];
}

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

fn trimmed(value: &Option<String>, max: usize) -> Option<String> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(|v| v.chars().take(max).collect())
}

// ------------------------------------------------------------------------------ spots

/// A place in the yard, with the trailer on it.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct YardSpot {
    pub id: i64,
    pub warehouse_id: i64,
    pub name: String,
    /// PARKING, STAGING or DROP
    pub spot_type: String,
    /// What the jockey scans (the name when not set)
    pub scan_code: Option<String>,
    pub map_x: Option<i64>,
    pub map_y: Option<i64>,
    pub map_width: Option<i64>,
    pub map_height: Option<i64>,
    pub trailer_id: Option<i64>,
    pub trailer_number: Option<String>,
}

/// A new or changed yard spot.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct YardSpotDto {
    /// Up to 32 characters, unique in the warehouse
    pub name: String,
    /// PARKING (default), STAGING or DROP
    #[serde(default)]
    pub spot_type: Option<String>,
    #[serde(default)]
    pub scan_code: Option<String>,
    #[serde(default)]
    pub map_x: Option<i64>,
    #[serde(default)]
    pub map_y: Option<i64>,
    #[serde(default)]
    pub map_width: Option<i64>,
    #[serde(default)]
    pub map_height: Option<i64>,
}

const SPOT_SELECT: &str = "SELECT s.id, s.warehouse_id, s.name, s.spot_type, s.scan_code, s.map_x, s.map_y, s.map_width, s.map_height,
        t.id AS trailer_id, t.trailer_number
    FROM yard_spots s LEFT JOIN yard_trailers t ON t.yard_spot_id = s.id AND t.departed_at IS NULL
    WHERE s.active";

pub async fn spots(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<YardSpot>> {
    Ok(query_as(sql(format!("{SPOT_SELECT} AND s.warehouse_id = ? ORDER BY CASE s.spot_type WHEN 'STAGING' THEN 0 WHEN 'PARKING' THEN 1 ELSE 2 END, s.name")))
        .bind(warehouse_id)
        .fetch_all(conn)
        .await?)
}

async fn find_spot(conn: &mut SqliteConnection, id: i64) -> FlowResult<YardSpot> {
    let spot: Option<YardSpot> = query_as(sql(format!("{SPOT_SELECT} AND s.id = ?"))).bind(id).fetch_optional(conn).await?;
    spot.ok_or_else(|| FlowError::NotFound(format!("Yard spot {id}")))
}

/// Adds a spot (`id` None) or changes one; returns its id.
pub async fn save_spot(conn: &mut SqliteConnection, warehouse_id: i64, id: Option<i64>, dto: &YardSpotDto, by: i64) -> FlowResult<i64> {
    let name = dto.name.trim();
    if name.is_empty() || name.chars().count() > 32 {
        return Err(FlowError::Invalid("A yard spot's name is 1 to 32 characters".to_string()));
    }
    let kind = dto.spot_type.as_deref().map(|t| t.trim().to_uppercase()).unwrap_or_else(|| spot_type::PARKING.to_string());
    if !spot_type::ALL.contains(&kind.as_str()) {
        return Err(FlowError::Invalid(format!("A yard spot is {}", spot_type::ALL.join(", "))));
    }
    validate_map_position(dto.map_x, dto.map_y, dto.map_width, dto.map_height).map_err(FlowError::Invalid)?;
    let warehouse: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)").bind(warehouse_id).fetch_one(&mut *conn).await?;
    if !warehouse {
        return Err(FlowError::NotFound(format!("Warehouse {warehouse_id}")));
    }
    let taken: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM yard_spots WHERE warehouse_id = ? AND upper(name) = upper(?) AND active AND id <> COALESCE(?, 0))")
        .bind(warehouse_id)
        .bind(name)
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
    if taken {
        return Err(FlowError::Conflict(format!("The yard already has a spot named {name}")));
    }
    let scan = trimmed(&dto.scan_code, 64);
    match id {
        Some(id) => {
            let spot = find_spot(conn, id).await?;
            if spot.warehouse_id != warehouse_id {
                return Err(FlowError::NotFound(format!("Yard spot {id} at warehouse {warehouse_id}")));
            }
            query("UPDATE yard_spots SET name = ?, spot_type = ?, scan_code = ?, map_x = ?, map_y = ?, map_width = ?, map_height = ?,
                    updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(name)
                .bind(&kind)
                .bind(scan)
                .bind(dto.map_x)
                .bind(dto.map_y)
                .bind(dto.map_width)
                .bind(dto.map_height)
                .bind(by)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            Ok(id)
        }
        None => Ok(sqlx::query_scalar::<_, i64>(
            "INSERT INTO yard_spots (warehouse_id, name, spot_type, scan_code, map_x, map_y, map_width, map_height, created_by, updated_by)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(warehouse_id)
        .bind(name)
        .bind(&kind)
        .bind(scan)
        .bind(dto.map_x)
        .bind(dto.map_y)
        .bind(dto.map_width)
        .bind(dto.map_height)
        .bind(by)
        .bind(by)
        .fetch_one(&mut *conn)
        .await?
        ),
    }
}

/// Removes a spot no trailer is on or moving to (409 otherwise).
pub async fn remove_spot(conn: &mut SqliteConnection, id: i64, by: i64) -> FlowResult<()> {
    let spot = find_spot(conn, id).await?;
    if let Some(t) = &spot.trailer_number {
        return Err(FlowError::Conflict(format!("Trailer {t} is on spot {}: move it first", spot.name)));
    }
    let moving: bool = query_scalar(sql(format!("SELECT EXISTS(SELECT 1 FROM work_tasks WHERE to_yard_spot_id = ? AND active AND status IN {})", LIVE)))
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
    if moving {
        return Err(FlowError::Conflict(format!("A yard move goes to spot {}: finish or cancel it first", spot.name)));
    }
    query("UPDATE yard_spots SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(by).bind(id).execute(&mut *conn).await?;
    Ok(())
}

const LIVE: &str = "('OPEN', 'ASSIGNED', 'IN_PROGRESS')";

// ------------------------------------------------------------------------------ trailers

/// A load on a trailer.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrailerLoad {
    pub id: i64,
    pub reference_number: Option<String>,
    /// RECEIVING, SHIPPING or TRANSFER
    pub load_type: String,
    pub status: String,
}

/// A trailer on site (or one that has left), with where it is, its loads and its clocks.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct YardTrailer {
    pub id: i64,
    pub warehouse_id: i64,
    pub trailer_number: String,
    pub carrier_company_id: Option<i64>,
    pub carrier_name: Option<String>,
    pub seal_number: Option<String>,
    /// EMPTY, LOADED or PARTIAL
    pub state: String,
    pub yard_spot_id: Option<i64>,
    pub spot_name: Option<String>,
    pub dock_id: Option<i64>,
    pub dock_name: Option<String>,
    /// "Dock #1", "Spot S1", or "Not placed"
    pub location: String,
    pub arrived_visit_id: Option<i64>,
    /// The visit that hooked it to take it away (set before it leaves)
    pub departed_visit_id: Option<i64>,
    pub arrived_at: DateTime<Utc>,
    pub moved_at: Option<DateTime<Utc>>,
    pub departed_at: Option<DateTime<Utc>>,
    pub note: Option<String>,
    /// Minutes since it arrived (to its departure, once gone)
    pub dwell_minutes: i64,
    /// The carrier's free time before detention
    pub free_hours: i64,
    /// Minutes past the free time (0 within it)
    pub detention_minutes: i64,
    /// The live yard move, if any
    pub move_task_id: Option<i64>,
    /// Where the live yard move takes it
    pub move_to: Option<String>,
    #[sqlx(skip)]
    pub loads: Vec<TrailerLoad>,
}

const TRAILER_SELECT: &str = "SELECT t.id, t.warehouse_id, t.trailer_number, t.carrier_company_id, COALESCE(co.name, t.carrier_name) AS carrier_name,
        t.seal_number, t.state, t.yard_spot_id, s.name AS spot_name, t.dock_id, d.name AS dock_name,
        CASE WHEN d.id IS NOT NULL THEN 'Dock ' || d.name WHEN s.id IS NOT NULL THEN 'Spot ' || s.name ELSE 'Not placed' END AS location,
        t.arrived_visit_id, t.departed_visit_id, t.arrived_at, t.moved_at, t.departed_at, t.note,
        CAST((julianday(COALESCE(t.departed_at, CURRENT_TIMESTAMP)) - julianday(t.arrived_at)) * 1440 AS INTEGER) AS dwell_minutes,
        COALESCE(co.detention_free_hours, 2) AS free_hours,
        MAX(0, CAST((julianday(COALESCE(t.departed_at, CURRENT_TIMESTAMP)) - julianday(t.arrived_at)) * 1440 AS INTEGER) - COALESCE(co.detention_free_hours, 2) * 60) AS detention_minutes,
        m.id AS move_task_id,
        CASE WHEN m.id IS NULL THEN NULL WHEN m.to_dock_id IS NOT NULL THEN 'Dock ' || md.name ELSE 'Spot ' || ms.name END AS move_to
    FROM yard_trailers t
    LEFT JOIN companies co ON co.id = t.carrier_company_id
    LEFT JOIN yard_spots s ON s.id = t.yard_spot_id
    LEFT JOIN docks d ON d.id = t.dock_id
    LEFT JOIN work_tasks m ON m.id = (SELECT w.id FROM work_tasks w WHERE w.trailer_id = t.id AND w.kind = 'YARD_MOVE' AND w.active
        AND w.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') ORDER BY w.id DESC LIMIT 1)
    LEFT JOIN docks md ON md.id = m.to_dock_id
    LEFT JOIN yard_spots ms ON ms.id = m.to_yard_spot_id";

async fn with_loads(conn: &mut SqliteConnection, mut trailers: Vec<YardTrailer>) -> FlowResult<Vec<YardTrailer>> {
    for t in &mut trailers {
        t.loads = query_as(
            "SELECT l.id, l.reference_number, l.load_type, l.status FROM yard_trailer_loads tl JOIN loads l ON l.id = tl.load_id WHERE tl.trailer_id = ? ORDER BY l.id",
        )
        .bind(t.id)
        .fetch_all(&mut *conn)
        .await?;
    }
    Ok(trailers)
}

/// The trailers on site at a warehouse, the longest waiting first.
pub async fn on_site(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<YardTrailer>> {
    let trailers = query_as(sql(format!("{TRAILER_SELECT} WHERE t.warehouse_id = ? AND t.departed_at IS NULL ORDER BY t.arrived_at, t.id")))
        .bind(warehouse_id)
        .fetch_all(&mut *conn)
        .await?;
    with_loads(conn, trailers).await
}

pub async fn find_trailer(conn: &mut SqliteConnection, id: i64) -> FlowResult<YardTrailer> {
    let t: Option<YardTrailer> = query_as(sql(format!("{TRAILER_SELECT} WHERE t.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    let t = t.ok_or_else(|| FlowError::NotFound(format!("Trailer {id}")))?;
    Ok(with_loads(conn, vec![t]).await?.remove(0))
}

/// The yard at a warehouse: its spots, its docks with the trailer on each, and the trailers.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Yard {
    pub warehouse_id: i64,
    pub spots: Vec<YardSpot>,
    pub docks: Vec<YardDock>,
    pub trailers: Vec<YardTrailer>,
}

/// A dock and the trailer at it.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct YardDock {
    pub id: i64,
    pub name: String,
    /// INBOUND, OUTBOUND or BOTH
    pub direction: String,
    pub scan_code: Option<String>,
    pub map_x: Option<i64>,
    pub map_y: Option<i64>,
    pub map_width: Option<i64>,
    pub map_height: Option<i64>,
    pub trailer_id: Option<i64>,
    pub trailer_number: Option<String>,
}

pub async fn yard(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Yard> {
    let docks = query_as(
        "SELECT d.id, d.name, d.direction, d.scan_code, d.map_x, d.map_y, d.map_width, d.map_height, t.id AS trailer_id, t.trailer_number
         FROM docks d LEFT JOIN yard_trailers t ON t.dock_id = d.id AND t.departed_at IS NULL
         WHERE d.warehouse_id = ? AND d.active ORDER BY d.name",
    )
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(Yard { warehouse_id, spots: spots(conn, warehouse_id).await?, docks, trailers: on_site(conn, warehouse_id).await? })
}

/// Changes what is known about a trailer.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TrailerDto {
    /// EMPTY, LOADED or PARTIAL
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub seal_number: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

pub async fn set_trailer(conn: &mut SqliteConnection, id: i64, dto: &TrailerDto, by: i64) -> FlowResult<YardTrailer> {
    let t = find_trailer(conn, id).await?;
    if t.departed_at.is_some() {
        return Err(FlowError::Conflict(format!("Trailer {} has left", t.trailer_number)));
    }
    let new_state = match dto.state.as_deref().map(|s| s.trim().to_uppercase()) {
        Some(s) if !state::ALL.contains(&s.as_str()) => return Err(FlowError::Invalid(format!("A trailer is {}", state::ALL.join(", ")))),
        Some(s) => s,
        None => t.state.clone(),
    };
    query("UPDATE yard_trailers SET state = ?, seal_number = COALESCE(?, seal_number), note = COALESCE(?, note), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(new_state)
        .bind(trimmed(&dto.seal_number, 64))
        .bind(dto.note.as_ref().map(|n| n.trim().chars().take(512).collect::<String>()))
        .bind(by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    find_trailer(conn, id).await
}

/// Why the trailer can't leave its dock now (one of its loads is being unloaded or loaded), if so.
async fn busy_at_dock(conn: &mut SqliteConnection, trailer_id: i64) -> Result<Option<String>, sqlx::Error> {
    let busy: Option<(String, String, i64, String)> = query_as(
        "SELECT t.trailer_number, d.name, l.id, l.status FROM yard_trailers t JOIN docks d ON d.id = t.dock_id
         JOIN yard_trailer_loads tl ON tl.trailer_id = t.id JOIN loads l ON l.id = tl.load_id
         WHERE t.id = ? AND l.status IN ('UNLOADING', 'LOADING') AND l.active ORDER BY l.id LIMIT 1",
    )
    .bind(trailer_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(busy.map(|(t, d, l, s)| format!("Trailer {t} can't leave dock {d}: load {l} is {s}")))
}

/// Whether a dock is free for a trailer: none is at it and no live move goes there.
async fn dock_taken(conn: &mut SqliteConnection, dock_id: i64, except_task: Option<i64>) -> Result<Option<String>, sqlx::Error> {
    let at: Option<String> = query_scalar("SELECT trailer_number FROM yard_trailers WHERE dock_id = ? AND departed_at IS NULL").bind(dock_id).fetch_optional(&mut *conn).await?;
    if let Some(t) = at {
        return Ok(Some(format!("trailer {t} is at it")));
    }
    let moving: Option<String> = query_scalar(sql(format!(
        "SELECT yt.trailer_number FROM work_tasks w JOIN yard_trailers yt ON yt.id = w.trailer_id
         WHERE w.to_dock_id = ? AND w.kind = 'YARD_MOVE' AND w.active AND w.status IN {LIVE} AND w.id <> COALESCE(?, 0) LIMIT 1"
    )))
    .bind(dock_id)
    .bind(except_task)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(moving.map(|t| format!("trailer {t} is being moved to it")))
}

async fn spot_taken(conn: &mut SqliteConnection, spot_id: i64, except_task: Option<i64>) -> Result<Option<String>, sqlx::Error> {
    let at: Option<String> = query_scalar("SELECT trailer_number FROM yard_trailers WHERE yard_spot_id = ? AND departed_at IS NULL").bind(spot_id).fetch_optional(&mut *conn).await?;
    if let Some(t) = at {
        return Ok(Some(format!("trailer {t} is on it")));
    }
    let moving: Option<String> = query_scalar(sql(format!(
        "SELECT yt.trailer_number FROM work_tasks w JOIN yard_trailers yt ON yt.id = w.trailer_id
         WHERE w.to_yard_spot_id = ? AND w.kind = 'YARD_MOVE' AND w.active AND w.status IN {LIVE} AND w.id <> COALESCE(?, 0) LIMIT 1"
    )))
    .bind(spot_id)
    .bind(except_task)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(moving.map(|t| format!("trailer {t} is being moved to it")))
}

/// The best free spot: STAGING first, then PARKING, then DROP.
async fn free_spot(conn: &mut SqliteConnection, warehouse_id: i64) -> Result<Option<(i64, String)>, sqlx::Error> {
    query_as(sql(format!(
        "SELECT s.id, s.name FROM yard_spots s WHERE s.warehouse_id = ? AND s.active
           AND NOT EXISTS (SELECT 1 FROM yard_trailers t WHERE t.yard_spot_id = s.id AND t.departed_at IS NULL)
           AND NOT EXISTS (SELECT 1 FROM work_tasks w WHERE w.to_yard_spot_id = s.id AND w.kind = 'YARD_MOVE' AND w.active AND w.status IN {LIVE})
         ORDER BY CASE s.spot_type WHEN 'STAGING' THEN 0 WHEN 'PARKING' THEN 1 ELSE 2 END, s.name, s.id LIMIT 1"
    )))
    .bind(warehouse_id)
    .fetch_optional(conn)
    .await
}

// ------------------------------------------------------------------------------ the gate

/// A trailer coming on site.
pub struct Arriving<'a> {
    pub warehouse_id: i64,
    pub visit_id: i64,
    pub trailer_number: &'a str,
    pub carrier_company_id: Option<i64>,
    pub carrier_name: Option<String>,
    pub seal_number: Option<String>,
    pub load_ids: &'a [i64],
    /// The matched appointment's dock: the trailer goes there when it is free
    pub appointment_dock_id: Option<i64>,
}

/// Where an arriving trailer was put.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub trailer_id: i64,
    pub trailer_number: String,
    /// EMPTY or LOADED
    pub state: String,
    pub dock_id: Option<i64>,
    pub yard_spot_id: Option<i64>,
    /// "Dock #1", "Spot S1" or "Not placed (no spot free)"
    pub location: String,
}

/// Puts an arriving trailer at its appointment's dock when free, else in the best free spot (or
/// nowhere, when none is). LOADED when it brings a receiving load, else EMPTY. At a dock its loads
/// go to that dock, as with a yard move; the caller runs [`after_move`] once it has committed, so
/// they go AT_DOCK too (KI-107).
pub async fn arrive(conn: &mut SqliteConnection, a: &Arriving<'_>, by: i64) -> FlowResult<Placement> {
    let number = a.trailer_number.trim();
    if number.is_empty() || number.chars().count() > 64 {
        return Err(FlowError::Invalid("The trailer number is up to 64 characters".to_string()));
    }
    let here: Option<i64> = query_scalar("SELECT id FROM yard_trailers WHERE warehouse_id = ? AND upper(trailer_number) = upper(?) AND departed_at IS NULL")
        .bind(a.warehouse_id)
        .bind(number)
        .fetch_optional(&mut *conn)
        .await?;
    if here.is_some() {
        return Err(FlowError::Conflict(format!("Trailer {number} is already in the yard")));
    }
    let mut inbound = false;
    for id in a.load_ids {
        let t: Option<String> = query_scalar("SELECT load_type FROM loads WHERE id = ?").bind(id).fetch_optional(&mut *conn).await?;
        inbound |= t.as_deref() == Some("RECEIVING");
    }
    let state = if inbound { state::LOADED } else { state::EMPTY };
    let (mut dock_id, mut spot_id, mut location) = (None, None, "Not placed (no spot free)".to_string());
    if let Some(d) = a.appointment_dock_id {
        if dock_taken(conn, d, None).await?.is_none() {
            let name: String = query_scalar("SELECT name FROM docks WHERE id = ?").bind(d).fetch_one(&mut *conn).await?;
            dock_id = Some(d);
            location = format!("Dock {name}");
        }
    }
    if dock_id.is_none() {
        if let Some((s, name)) = free_spot(conn, a.warehouse_id).await? {
            spot_id = Some(s);
            location = format!("Spot {name}");
        }
    }
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO yard_trailers (warehouse_id, trailer_number, carrier_company_id, carrier_name, seal_number, state, yard_spot_id, dock_id,
            arrived_visit_id, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(a.warehouse_id)
    .bind(number)
    .bind(a.carrier_company_id)
    .bind(&a.carrier_name)
    .bind(&a.seal_number)
    .bind(state)
    .bind(spot_id)
    .bind(dock_id)
    .bind(a.visit_id)
    .bind(by)
    .bind(by)
    .fetch_one(&mut *conn)
    .await?
    ;
    for load in a.load_ids {
        query("INSERT OR IGNORE INTO yard_trailer_loads (trailer_id, load_id) VALUES (?, ?)").bind(id).bind(load).execute(&mut *conn).await?;
    }
    if let Some(d) = dock_id {
        query("UPDATE loads SET dock_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
               WHERE id IN (SELECT load_id FROM yard_trailer_loads WHERE trailer_id = ?) AND status NOT IN ('COMPLETED', 'CANCELLED')")
            .bind(d)
            .bind(by)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(Placement { trailer_id: id, trailer_number: number.to_string(), state: state.to_string(), dock_id, yard_spot_id: spot_id, location })
}

/// A check-in names a trailer in the yard to take away: the visit is recorded on it, and it leaves
/// at check-out. Its loads are the visit's too. Returns the trailer's id.
pub async fn hook(conn: &mut SqliteConnection, warehouse_id: i64, visit_id: i64, trailer_number: &str, load_ids: &[i64], by: i64) -> FlowResult<i64> {
    let number = trailer_number.trim();
    let found: Option<(i64, Option<i64>)> =
        query_as("SELECT id, departed_visit_id FROM yard_trailers WHERE warehouse_id = ? AND upper(trailer_number) = upper(?) AND departed_at IS NULL")
            .bind(warehouse_id)
            .bind(number)
            .fetch_optional(&mut *conn)
            .await?;
    let (id, hooked) = found.ok_or_else(|| FlowError::Invalid(format!("Trailer {number} isn't in the yard")))?;
    if let Some(v) = hooked {
        return Err(FlowError::Conflict(format!("Trailer {number} is already being taken by visit {v}")));
    }
    query("UPDATE yard_trailers SET departed_visit_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(visit_id)
        .bind(by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    for load in load_ids {
        query("INSERT OR IGNORE INTO yard_trailer_loads (trailer_id, load_id) VALUES (?, ?)").bind(id).bind(load).execute(&mut *conn).await?;
    }
    Ok(id)
}

/// Check-out: the visit's own trailer leaves with it unless it is dropped, and a trailer it hooked
/// leaves. A trailer can't leave a dock where one of its loads is being unloaded or loaded (409).
/// Returns the trailers that left.
pub async fn depart_for_visit(conn: &mut SqliteConnection, visit_id: i64, drop_trailer: bool, by: i64) -> FlowResult<Vec<i64>> {
    let own: Vec<i64> = query_scalar("SELECT id FROM yard_trailers WHERE arrived_visit_id = ? AND departed_at IS NULL AND departed_visit_id IS NULL")
        .bind(visit_id)
        .fetch_all(&mut *conn)
        .await?;
    let hooked: Vec<i64> = query_scalar("SELECT id FROM yard_trailers WHERE departed_visit_id = ? AND departed_at IS NULL").bind(visit_id).fetch_all(&mut *conn).await?;
    if drop_trailer && own.is_empty() {
        return Err(FlowError::Invalid(format!("Visit {visit_id} brought no trailer to drop")));
    }
    let leaving: Vec<i64> = if drop_trailer { hooked } else { own.into_iter().chain(hooked).collect() };
    for id in &leaving {
        if let Some(why) = busy_at_dock(conn, *id).await? {
            return Err(FlowError::Conflict(why));
        }
    }
    for id in &leaving {
        query("UPDATE yard_trailers SET departed_at = CURRENT_TIMESTAMP, departed_visit_id = ?, yard_spot_id = NULL, dock_id = NULL,
                updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(visit_id)
            .bind(by)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        // Its moves are moot, and its detention is over
        query(sql(format!(
            "UPDATE work_tasks SET status = 'CANCELLED', finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
             WHERE trailer_id = ? AND kind = 'YARD_MOVE' AND active AND status IN {LIVE}"
        )))
        .bind(by)
        .bind(id)
        .execute(&mut *conn)
        .await?;
        close_detention(conn, *id, "The trailer left").await?;
    }
    Ok(leaving)
}

async fn close_detention(conn: &mut SqliteConnection, trailer_id: i64, note: &str) -> Result<(), sqlx::Error> {
    query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_at = CURRENT_TIMESTAMP WHERE code = ? AND ref_id = ? AND status = 'NEW' AND active")
        .bind(note)
        .bind(ExceptionCode::TrailerDetention as i32)
        .bind(trailer_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A trailer as an event's data (schemaVersion 1).
pub fn event_data(t: &YardTrailer) -> serde_json::Value {
    serde_json::json!({
        "schemaVersion": 1, "trailerId": t.id, "warehouseId": t.warehouse_id, "trailerNumber": t.trailer_number,
        "carrierCompanyId": t.carrier_company_id, "carrierName": t.carrier_name, "state": t.state, "location": t.location,
        "dockId": t.dock_id, "yardSpotId": t.yard_spot_id, "arrivedAt": t.arrived_at, "departedAt": t.departed_at,
        "dwellMinutes": t.dwell_minutes, "detentionMinutes": t.detention_minutes,
        "loadIds": t.loads.iter().map(|l| l.id).collect::<Vec<_>>(),
    })
}

// ------------------------------------------------------------------------------ moves

/// A yard move to make: to a spot or a dock.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct YardMoveDto {
    pub trailer_id: i64,
    #[serde(default)]
    pub to_spot_id: Option<i64>,
    #[serde(default)]
    pub to_dock_id: Option<i64>,
    /// 1 (most urgent) to 5; default 3
    #[serde(default)]
    pub priority: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Makes a YARD_MOVE task. The trailer must be on site without a live move, the destination
/// free (409 when a trailer is at it or moving to it), and the trailer free to leave its dock.
pub async fn create_move(conn: &mut SqliteConnection, dto: &YardMoveDto, by: i64) -> FlowResult<i64> {
    let t = find_trailer(conn, dto.trailer_id).await?;
    if t.departed_at.is_some() {
        return Err(FlowError::Invalid(format!("Trailer {} has left", t.trailer_number)));
    }
    if let Some(task) = t.move_task_id {
        return Err(FlowError::Conflict(format!("Trailer {} already has a yard move (task {task})", t.trailer_number)));
    }
    let priority = dto.priority.unwrap_or(3);
    if !(1..=5).contains(&priority) {
        return Err(FlowError::Invalid("The priority is 1 (most urgent) to 5".to_string()));
    }
    if let Some(why) = busy_at_dock(conn, t.id).await? {
        return Err(FlowError::Conflict(why));
    }
    let destination = match (dto.to_spot_id, dto.to_dock_id) {
        (Some(s), None) => {
            let spot: Option<(i64, String)> = query_as("SELECT warehouse_id, name FROM yard_spots WHERE id = ? AND active").bind(s).fetch_optional(&mut *conn).await?;
            let (wh, name) = spot.ok_or_else(|| FlowError::Invalid(format!("Unknown yard spot {s}")))?;
            if wh != t.warehouse_id {
                return Err(FlowError::Invalid(format!("Spot {name} is at another warehouse")));
            }
            if t.yard_spot_id == Some(s) {
                return Err(FlowError::Invalid(format!("Trailer {} is already on spot {name}", t.trailer_number)));
            }
            if let Some(why) = spot_taken(conn, s, None).await? {
                return Err(FlowError::Conflict(format!("Spot {name} isn't free: {why}")));
            }
            format!("spot {name}")
        }
        (None, Some(d)) => {
            let dock: Option<(i64, String)> = query_as("SELECT warehouse_id, name FROM docks WHERE id = ? AND active").bind(d).fetch_optional(&mut *conn).await?;
            let (wh, name) = dock.ok_or_else(|| FlowError::Invalid(format!("Unknown dock {d}")))?;
            if wh != t.warehouse_id {
                return Err(FlowError::Invalid(format!("Dock {name} is at another warehouse")));
            }
            if t.dock_id == Some(d) {
                return Err(FlowError::Invalid(format!("Trailer {} is already at dock {name}", t.trailer_number)));
            }
            if let Some(why) = dock_taken(conn, d, None).await? {
                return Err(FlowError::Conflict(format!("Dock {name} isn't free: {why}")));
            }
            format!("dock {name}")
        }
        _ => return Err(FlowError::Invalid("Give one destination: toSpotId or toDockId".to_string())),
    };
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO work_tasks (warehouse_id, kind, status, trailer_id, from_yard_spot_id, from_dock_id, to_yard_spot_id, to_dock_id, priority, note, created_by, updated_by)
         VALUES (?, 'YARD_MOVE', 'OPEN', ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(t.warehouse_id)
    .bind(t.id)
    .bind(t.yard_spot_id)
    .bind(t.dock_id)
    .bind(dto.to_spot_id)
    .bind(dto.to_dock_id)
    .bind(priority)
    .bind(dto.note.as_ref().map(|n| n.trim().chars().take(256).collect::<String>()).filter(|n| !n.is_empty()))
    .bind(by)
    .bind(by)
    .fetch_one(&mut *conn)
    .await?
    ;
    floor::record(conn, id, floor::event::CREATED, by, Some(format!("Trailer {} to {destination}", t.trailer_number))).await?;
    Ok(id)
}

/// What confirming a yard move did.
#[derive(Debug, Clone)]
pub struct Moved {
    pub trailer_id: i64,
    pub message: String,
    /// Arrived at this dock: its loads go there and AT_DOCK ([`after_move`])
    pub dock_id: Option<i64>,
}

/// The jockey confirms a yard move by scanning the destination's code (or name). The task must be
/// theirs or open; the destination still free; the trailer free to leave its dock.
pub async fn confirm_move(conn: &mut SqliteConnection, task_id: i64, scan: &str, user: &AuthenticatedUser) -> FlowResult<Moved> {
    #[derive(FromRow)]
    struct MoveRow {
        status: String,
        kind: String,
        assigned_to: Option<i64>,
        held: bool,
        trailer_id: Option<i64>,
        to_yard_spot_id: Option<i64>,
        to_dock_id: Option<i64>,
    }
    let m: Option<MoveRow> = query_as("SELECT status, kind, assigned_to, held, trailer_id, to_yard_spot_id, to_dock_id FROM work_tasks WHERE id = ? AND active")
        .bind(task_id)
        .fetch_optional(&mut *conn)
        .await?;
    let m = m.ok_or_else(|| FlowError::NotFound(format!("Task {task_id}")))?;
    if m.kind != kind::YARD_MOVE {
        return Err(FlowError::Invalid(format!("Task {task_id} isn't a yard move")));
    }
    if !["OPEN", "ASSIGNED", "IN_PROGRESS"].contains(&m.status.as_str()) {
        return Err(FlowError::Conflict(format!("Task {task_id} is {}", m.status)));
    }
    if m.assigned_to.is_some_and(|a| a != user.user_id) {
        return Err(FlowError::Conflict(format!("Task {task_id} is someone else's")));
    }
    if m.held {
        return Err(FlowError::Conflict(format!("Task {task_id} is held by a supervisor")));
    }
    let trailer_id = m.trailer_id.ok_or_else(|| FlowError::Invalid(format!("Task {task_id} has no trailer")))?;
    let t = find_trailer(conn, trailer_id).await?;
    let scan = scan.trim();
    let (name, code, taken) = if let Some(s) = m.to_yard_spot_id {
        let (name, code): (String, Option<String>) = query_as("SELECT name, scan_code FROM yard_spots WHERE id = ?").bind(s).fetch_one(&mut *conn).await?;
        (format!("spot {name}"), code.unwrap_or(name), spot_taken(conn, s, Some(task_id)).await?)
    } else {
        let d = m.to_dock_id.ok_or_else(|| FlowError::Invalid(format!("Task {task_id} has no destination")))?;
        let (name, code): (String, Option<String>) = query_as("SELECT name, scan_code FROM docks WHERE id = ?").bind(d).fetch_one(&mut *conn).await?;
        (format!("dock {name}"), code.unwrap_or(name), dock_taken(conn, d, Some(task_id)).await?)
    };
    if !scan.eq_ignore_ascii_case(&code) {
        floor::record(conn, task_id, floor::event::REFUSED, user.user_id, Some(format!("Scanned {scan} for {name}"))).await?;
        return Err(FlowError::Invalid(format!("That isn't {name}: scan {code}")));
    }
    if let Some(why) = taken {
        return Err(FlowError::Conflict(format!("{} isn't free: {why}", capitalize(&name))));
    }
    if let Some(why) = busy_at_dock(conn, trailer_id).await? {
        return Err(FlowError::Conflict(why));
    }
    query("UPDATE yard_trailers SET yard_spot_id = ?, dock_id = ?, moved_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(m.to_yard_spot_id)
        .bind(m.to_dock_id)
        .bind(user.user_id)
        .bind(trailer_id)
        .execute(&mut *conn)
        .await?;
    query("UPDATE work_tasks SET status = 'DONE', assigned_to = COALESCE(assigned_to, ?), claimed_at = COALESCE(claimed_at, CURRENT_TIMESTAMP),
            started_at = COALESCE(started_at, CURRENT_TIMESTAMP), finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(task_id)
        .execute(&mut *conn)
        .await?;
    if let Some(d) = m.to_dock_id {
        // Its loads are at this dock now
        query("UPDATE loads SET dock_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
               WHERE id IN (SELECT load_id FROM yard_trailer_loads WHERE trailer_id = ?) AND status NOT IN ('COMPLETED', 'CANCELLED')")
            .bind(d)
            .bind(user.user_id)
            .bind(trailer_id)
            .execute(&mut *conn)
            .await?;
    }
    crate::labor::service::back_at_work(conn, user.user_id, None).await?;
    Ok(Moved { trailer_id, message: format!("Trailer {} is at {name}", t.trailer_number), dock_id: m.to_dock_id })
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// After a move is committed: at a dock, the trailer's open loads that haven't arrived move
/// AT_DOCK (their appointments follow); the move event is sent.
pub async fn after_move(app: &AppState, moved: &Moved, user: &AuthenticatedUser) -> FlowResult<()> {
    if moved.dock_id.is_some() {
        let loads: Vec<i64> = query_scalar(
            "SELECT l.id FROM yard_trailer_loads tl JOIN loads l ON l.id = tl.load_id WHERE tl.trailer_id = ? AND l.status IN ('SCHEDULED', 'IN_TRANSIT') AND l.active ORDER BY l.id",
        )
        .bind(moved.trailer_id)
        .fetch_all(&app.pool)
        .await?;
        for id in loads {
            crate::loads::change_load_status(id, "AT_DOCK", user, app).await?;
        }
    }
    let mut conn = app.pool.acquire().await?;
    let t = find_trailer(&mut conn, moved.trailer_id).await?;
    crate::integrations::emit(app, crate::integrations::event::YARD_TRAILER_MOVED, event_data(&t));
    Ok(())
}

/// The trailer's state follows its loads: inbound, LOADED until unloading starts, PARTIAL while
/// unloading, EMPTY once all are finished; outbound, PARTIAL while loading and LOADED once all are
/// completed. A trailer whose loads are all finished is out of detention.
pub async fn on_load_status(conn: &mut SqliteConnection, load_id: i64, by: i64) -> Result<(), sqlx::Error> {
    let trailers: Vec<i64> = query_scalar(
        "SELECT t.id FROM yard_trailer_loads tl JOIN yard_trailers t ON t.id = tl.trailer_id WHERE tl.load_id = ? AND t.departed_at IS NULL",
    )
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;
    for id in trailers {
        let (r_total, r_open, r_started, s_total, s_done, s_started): (i64, i64, i64, i64, i64, i64) = query_as(
            "SELECT COALESCE(SUM(l.load_type = 'RECEIVING'), 0),
                    COALESCE(SUM(l.load_type = 'RECEIVING' AND l.status NOT IN ('COMPLETED', 'CANCELLED')), 0),
                    COALESCE(SUM(l.load_type = 'RECEIVING' AND l.status IN ('UNLOADING', 'COMPLETED')), 0),
                    COALESCE(SUM(l.load_type <> 'RECEIVING' AND l.status <> 'CANCELLED'), 0),
                    COALESCE(SUM(l.load_type <> 'RECEIVING' AND l.status = 'COMPLETED'), 0),
                    COALESCE(SUM(l.load_type <> 'RECEIVING' AND l.status IN ('LOADING', 'COMPLETED')), 0)
             FROM yard_trailer_loads tl JOIN loads l ON l.id = tl.load_id WHERE tl.trailer_id = ?",
        )
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
        let inbound = if r_total == 0 || r_open == 0 {
            state::EMPTY
        } else if r_started > 0 {
            state::PARTIAL
        } else {
            state::LOADED
        };
        let new_state = if s_total > 0 && r_open == 0 {
            if s_done == s_total {
                state::LOADED
            } else if s_started > 0 {
                state::PARTIAL
            } else {
                state::EMPTY
            }
        } else {
            inbound
        };
        query("UPDATE yard_trailers SET state = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND state <> ?")
            .bind(new_state)
            .bind(by)
            .bind(id)
            .bind(new_state)
            .execute(&mut *conn)
            .await?;
        let open: i64 = query_scalar(
            "SELECT COUNT(*) FROM yard_trailer_loads tl JOIN loads l ON l.id = tl.load_id WHERE tl.trailer_id = ? AND l.status NOT IN ('COMPLETED', 'CANCELLED')",
        )
        .bind(id)
        .fetch_one(&mut *conn)
        .await?;
        if open == 0 {
            close_detention(conn, id, "Its loads are finished").await?;
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------ detention

/// Trailers on site past their carrier's free time with loads not finished: (warehouse, trailer, message).
pub async fn detained(conn: &mut SqliteConnection) -> Result<Vec<(i64, i64, String)>, sqlx::Error> {
    let rows: Vec<(i64, i64, String, Option<String>, i64, i64)> = query_as(
        "SELECT t.warehouse_id, t.id, t.trailer_number, COALESCE(co.name, t.carrier_name),
                CAST((julianday(CURRENT_TIMESTAMP) - julianday(t.arrived_at)) * 1440 AS INTEGER) AS minutes,
                COALESCE(co.detention_free_hours, 2)
         FROM yard_trailers t LEFT JOIN companies co ON co.id = t.carrier_company_id
         WHERE t.departed_at IS NULL
           AND (julianday(CURRENT_TIMESTAMP) - julianday(t.arrived_at)) * 24 > COALESCE(co.detention_free_hours, 2)
           AND EXISTS (SELECT 1 FROM yard_trailer_loads tl JOIN loads l ON l.id = tl.load_id WHERE tl.trailer_id = t.id AND l.status NOT IN ('COMPLETED', 'CANCELLED'))",
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(wh, id, number, carrier, minutes, free)| {
            let hours = minutes as f64 / 60.0;
            let carrier = carrier.map(|c| format!(" ({c})")).unwrap_or_default();
            (wh, id, format!("Trailer {number}{carrier} has been in the yard {:.1} hours, past its {free} free hours, with loads not finished", hours))
        })
        .collect())
}

/// The direction a trailer's work needs: INBOUND when it brings a receiving load, else OUTBOUND.
async fn direction_of(conn: &mut SqliteConnection, trailer_id: i64) -> Result<&'static str, sqlx::Error> {
    let inbound: bool = query_scalar(
        "SELECT EXISTS(SELECT 1 FROM yard_trailer_loads tl JOIN loads l ON l.id = tl.load_id WHERE tl.trailer_id = ? AND l.load_type = 'RECEIVING' AND l.status NOT IN ('COMPLETED', 'CANCELLED'))",
    )
    .bind(trailer_id)
    .fetch_one(conn)
    .await?;
    Ok(if inbound { "INBOUND" } else { "OUTBOUND" })
}

/// The first free dock of the direction the trailer's work needs (action 290), for a trailer in
/// the yard (not at a dock) without a live move.
pub async fn free_dock_for(conn: &mut SqliteConnection, trailer_id: i64) -> FlowResult<Option<(i64, String)>> {
    let t = find_trailer(conn, trailer_id).await?;
    if t.departed_at.is_some() || t.dock_id.is_some() || t.move_task_id.is_some() {
        return Ok(None);
    }
    let direction = direction_of(conn, trailer_id).await?;
    Ok(query_as(sql(format!(
        "SELECT d.id, d.name FROM docks d WHERE d.warehouse_id = ? AND d.active AND d.direction IN (?, 'BOTH')
           AND NOT EXISTS (SELECT 1 FROM yard_trailers t WHERE t.dock_id = d.id AND t.departed_at IS NULL)
           AND NOT EXISTS (SELECT 1 FROM work_tasks w WHERE w.to_dock_id = d.id AND w.kind = 'YARD_MOVE' AND w.active AND w.status IN {LIVE})
         ORDER BY d.name, d.id LIMIT 1"
    )))
    .bind(t.warehouse_id)
    .bind(direction)
    .fetch_optional(&mut *conn)
    .await?)
}

/// Sets a carrier's free time in the yard before detention (0 to 72 hours).
pub async fn set_free_hours(conn: &mut SqliteConnection, company_id: i64, hours: i64, by: i64) -> FlowResult<()> {
    if !(0..=72).contains(&hours) {
        return Err(FlowError::Invalid("Free time is 0 to 72 hours".to_string()));
    }
    let carrier: Option<bool> = query_scalar("SELECT is_carrier FROM companies WHERE id = ? AND active").bind(company_id).fetch_optional(&mut *conn).await?;
    match carrier {
        None => return Err(FlowError::NotFound(format!("Company {company_id}"))),
        Some(false) => return Err(FlowError::Invalid(format!("Company {company_id} isn't a carrier"))),
        _ => {}
    }
    query("UPDATE companies SET detention_free_hours = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(hours)
        .bind(by)
        .bind(company_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

// ------------------------------------------------------------------------------ reports

/// Dwell and detention for one carrier in one month (by arrival, on the warehouse's clock).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DwellRow {
    pub carrier_company_id: Option<i64>,
    /// "No carrier" when unknown
    pub carrier_name: String,
    /// YYYY-MM
    pub month: String,
    pub trailers: i64,
    /// Still on site
    pub on_site: i64,
    pub avg_dwell_hours: f64,
    pub max_dwell_hours: f64,
    /// Trailers that went past their free time
    pub detained: i64,
    pub detention_hours: f64,
}

/// Dwell and detention per carrier and month of arrival. `from`, `to` and the months are the
/// warehouse's days (`tz`), not UTC ones (KI-108): a trailer in at 20:00 on 31 December in
/// California counts in December.
pub async fn dwell_report(conn: &mut SqliteConnection, warehouse_id: i64, from: NaiveDate, to: NaiveDate, tz: chrono_tz::Tz) -> FlowResult<Vec<DwellRow>> {
    if to < from {
        return Err(FlowError::Invalid("to is before from".to_string()));
    }
    // A day either side in UTC covers every zone; the exact days are checked below.
    let trailers: Vec<(Option<i64>, String, chrono::NaiveDateTime, bool, f64, f64)> = query_as(
        "SELECT t.carrier_company_id, COALESCE(co.name, t.carrier_name, 'No carrier'), datetime(t.arrived_at),
                t.departed_at IS NULL,
                (julianday(COALESCE(t.departed_at, CURRENT_TIMESTAMP)) - julianday(t.arrived_at)) * 24,
                CAST(COALESCE(co.detention_free_hours, 2) AS REAL)
         FROM yard_trailers t LEFT JOIN companies co ON co.id = t.carrier_company_id
         WHERE t.warehouse_id = ? AND date(t.arrived_at) BETWEEN date(?, '-1 day') AND date(?, '+1 day')",
    )
    .bind(warehouse_id)
    .bind(from.to_string())
    .bind(to.to_string())
    .fetch_all(conn)
    .await?;
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let mut groups: std::collections::BTreeMap<(String, String, Option<i64>), (DwellRow, f64)> = std::collections::BTreeMap::new();
    for (carrier_id, carrier_name, arrived, on_site, dwell, free) in trailers {
        let local = arrived.and_utc().with_timezone(&tz).date_naive();
        if local < from || local > to {
            continue;
        }
        let month = local.format("%Y-%m").to_string();
        // Newest month first, then by carrier name
        let key = (format!("{:06}", 999_999 - local.format("%Y%m").to_string().parse::<i64>().unwrap_or(0)), carrier_name.clone(), carrier_id);
        let (row, total) = groups.entry(key).or_insert_with(|| {
            (DwellRow { carrier_company_id: carrier_id, carrier_name, month, trailers: 0, on_site: 0, avg_dwell_hours: 0.0, max_dwell_hours: 0.0, detained: 0, detention_hours: 0.0 }, 0.0)
        });
        row.trailers += 1;
        row.on_site += on_site as i64;
        row.max_dwell_hours = row.max_dwell_hours.max(dwell);
        row.detained += (dwell > free) as i64;
        row.detention_hours += (dwell - free).max(0.0);
        *total += dwell;
    }
    Ok(groups
        .into_values()
        .map(|(mut row, total)| {
            row.avg_dwell_hours = round(total / row.trailers as f64);
            row.max_dwell_hours = round(row.max_dwell_hours);
            row.detention_hours = round(row.detention_hours);
            row
        })
        .collect())
}

pub fn dwell_csv(rows: &[DwellRow]) -> String {
    let mut out = String::from("carrier,month,trailers,on_site,avg_dwell_hours,max_dwell_hours,detained,detention_hours\n");
    for r in rows {
        let name = crate::reports::csv_field(&r.carrier_name);
        out.push_str(&format!(
            "{name},{},{},{},{},{},{},{}\n",
            r.month, r.trailers, r.on_site, r.avg_dwell_hours, r.max_dwell_hours, r.detained, r.detention_hours
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_start_with_a_capital() {
        assert_eq!(capitalize("dock #1"), "Dock #1");
        assert_eq!(capitalize(""), "");
    }
}
