//! Holds, quarantine and QC (agent_docs/design.md §16.4).
//!
//! A hold covers lots by scope (a lot, pallet, location, SKU, or SKU and lot code). Whether a lot
//! is held is never stored on the lot: the `lot_holds_v` view works it out from the active holds,
//! and every check reads that view. Held stock can't be allocated, picked, cross-docked, moved
//! anywhere but a QUARANTINE location, or shipped.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::integrations::{self, event};
use crate::inventory::ledger;

/// What a hold covers (`inventory_holds.scope_type`).
pub mod scope {
    pub const LOT: &str = "LOT";
    pub const PALLET: &str = "PALLET";
    pub const LOCATION: &str = "LOCATION";
    pub const SKU: &str = "SKU";
    pub const SKU_LOT_CODE: &str = "SKU_LOT_CODE";
    /// A SKU's lots by best-by or receipt date (decision D4 of Group C, for recalls)
    pub const SKU_DATE_RANGE: &str = "SKU_DATE_RANGE";
    pub const ALL: [&str; 6] = [LOT, PALLET, LOCATION, SKU, SKU_LOT_CODE, SKU_DATE_RANGE];
}

pub const QC_PENDING: &str = "QC_PENDING";
pub const QC_FAILED: &str = "QC_FAILED";
pub const TEMPERATURE: &str = "TEMPERATURE";
/// Stock that arrived damaged (design.md §19.2), among others
pub const DAMAGE: &str = "DAMAGE";
/// Why stock is held.
pub const REASONS: [&str; 10] =
    [QC_PENDING, QC_FAILED, DAMAGE, RECALL, "CUSTOMER", "INVESTIGATION", TEMPERATURE, "RETURN_PENDING", "RTV_PENDING", "REFURBISH"];
pub const RECALL: &str = "RECALL";
/// The storage space type that takes held stock.
pub const QUARANTINE: &str = "QUARANTINE";
/// The adjustment reason a failed REJECT inspection posts.
pub const QUALITY_REJECT: &str = "QUALITY_REJECT";

/// SQL: lots that are stock (the statuses a hold matters for).
const STOCK_SQL: &str = "l.active AND l.status IN ('RECEIVED', 'STORED', 'PICKED')";

/// A list of ids for `instr(?, ',' || id || ',')`.
fn id_list(ids: &[i64]) -> String {
    format!(",{},", ids.iter().map(i64::to_string).collect::<Vec<_>>().join(","))
}

// ------------------------------------------------------------------------------ holds

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Hold {
    pub id: i64,
    /// LOT, PALLET, LOCATION, SKU, SKU_LOT_CODE or SKU_DATE_RANGE
    pub scope_type: String,
    /// The lot, pallet or location id
    pub scope_id: Option<i64>,
    pub sku: Option<String>,
    pub lot_code: Option<String>,
    /// SKU_DATE_RANGE: BEST_BY or RECEIVED, from and to inclusive
    pub date_field: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    /// The recall that placed it
    pub recall_id: Option<i64>,
    /// 0 = every warehouse
    pub warehouse_id: i64,
    /// What it covers, for people: "Lot L-1", "Location A-01", "SKU 1000 lot 24A"
    pub scope_label: String,
    pub reason: String,
    pub note: Option<String>,
    /// ACTIVE or RELEASED
    pub status: String,
    /// The QC rule that placed it on receipt
    pub qc_rule_id: Option<i64>,
    pub placed_by: i64,
    pub placed_by_name: Option<String>,
    pub placed_at: DateTime<Utc>,
    pub released_by_name: Option<String>,
    pub released_at: Option<DateTime<Utc>>,
    pub release_note: Option<String>,
    /// Lots of stock it covers now (0 once released)
    pub lots: i64,
    /// Base units it covers now
    pub units: i64,
}

const HOLD_SELECT: &str = "SELECT h.id, h.scope_type, h.scope_id, h.sku, h.lot_code, h.date_field, CAST(h.date_from AS TEXT) AS date_from,
        CAST(h.date_to AS TEXT) AS date_to, h.recall_id, h.warehouse_id,
        CASE h.scope_type
            WHEN 'LOT' THEN 'Lot ' || COALESCE((SELECT scan_code FROM lots WHERE id = h.scope_id), h.scope_id)
            WHEN 'PALLET' THEN 'Pallet ' || COALESCE((SELECT scan_code FROM pallets WHERE id = h.scope_id), h.scope_id)
            WHEN 'LOCATION' THEN 'Location ' || COALESCE((SELECT name FROM storage_space WHERE id = h.scope_id), h.scope_id)
            WHEN 'SKU' THEN 'SKU ' || h.sku
            WHEN 'SKU_DATE_RANGE' THEN 'SKU ' || h.sku || CASE h.date_field WHEN 'BEST_BY' THEN ' best by ' ELSE ' received ' END
                || h.date_from || ' to ' || h.date_to
            ELSE 'SKU ' || h.sku || ' lot ' || h.lot_code END AS scope_label,
        h.reason, h.note, h.status, h.qc_rule_id, h.placed_by, pu.first_name || ' ' || pu.last_name AS placed_by_name, h.placed_at,
        ru.first_name || ' ' || ru.last_name AS released_by_name, h.released_at, h.release_note,
        (SELECT COUNT(*) FROM lot_holds_v v JOIN lots l ON l.id = v.lot_id WHERE v.hold_id = h.id AND l.active AND l.status IN ('RECEIVED', 'STORED', 'PICKED')) AS lots,
        (SELECT COALESCE(SUM(l.item_qty), 0) FROM lot_holds_v v JOIN lots l ON l.id = v.lot_id WHERE v.hold_id = h.id AND l.active AND l.status IN ('RECEIVED', 'STORED', 'PICKED')) AS units
    FROM inventory_holds h LEFT JOIN users pu ON pu.id = h.placed_by LEFT JOIN users ru ON ru.id = h.released_by
    WHERE h.active";

pub async fn find_hold(conn: &mut SqliteConnection, id: i64) -> FlowResult<Hold> {
    let h: Option<Hold> = query_as(sqlx::AssertSqlSafe(format!("{HOLD_SELECT} AND h.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    h.ok_or_else(|| FlowError::NotFound(format!("Hold {id}")))
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HoldFilter {
    pub warehouse_id: Option<i64>,
    /// ACTIVE (the default) or RELEASED; ALL for both
    pub status: Option<String>,
    /// Holds covering this lot now
    pub lot_id: Option<i64>,
    pub sku: Option<String>,
    pub reason: Option<String>,
}

pub async fn find_holds(conn: &mut SqliteConnection, f: &HoldFilter) -> FlowResult<Vec<Hold>> {
    let status = f.status.as_deref().unwrap_or("ACTIVE").to_uppercase();
    Ok(query_as(sqlx::AssertSqlSafe(format!(
        "{HOLD_SELECT} AND (? = 'ALL' OR h.status = ?) AND (? IS NULL OR h.warehouse_id IN (0, ?))
           AND (? IS NULL OR h.id IN (SELECT hold_id FROM lot_holds_v WHERE lot_id = ?)) AND (? IS NULL OR h.sku = ?) AND (? IS NULL OR h.reason = ?)
         ORDER BY h.status = 'ACTIVE' DESC, h.placed_at DESC, h.id DESC LIMIT 500"
    )))
    .bind(&status)
    .bind(&status)
    .bind(f.warehouse_id)
    .bind(f.warehouse_id)
    .bind(f.lot_id)
    .bind(f.lot_id)
    .bind(&f.sku)
    .bind(&f.sku)
    .bind(&f.reason)
    .bind(&f.reason)
    .fetch_all(&mut *conn)
    .await?)
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HoldDto {
    /// LOT, PALLET, LOCATION, SKU, SKU_LOT_CODE or SKU_DATE_RANGE
    pub scope_type: String,
    /// For LOT, PALLET and LOCATION: the lot, pallet or storage location id
    #[serde(default)]
    pub scope_id: Option<i64>,
    /// For SKU and SKU_LOT_CODE
    #[serde(default)]
    pub sku: Option<String>,
    /// For SKU_LOT_CODE: the lot code (a lot's scan code), e.g. a recalled batch
    #[serde(default)]
    pub lot_code: Option<String>,
    /// For SKU_DATE_RANGE: BEST_BY or RECEIVED
    #[serde(default)]
    pub date_field: Option<String>,
    /// For SKU_DATE_RANGE: YYYY-MM-DD, both included
    #[serde(default)]
    pub date_from: Option<String>,
    #[serde(default)]
    pub date_to: Option<String>,
    /// For SKU, SKU_LOT_CODE and SKU_DATE_RANGE: one warehouse, or 0 / absent for every warehouse
    #[serde(default)]
    pub warehouse_id: Option<i64>,
    /// QC_PENDING, QC_FAILED, DAMAGE, RECALL, CUSTOMER, INVESTIGATION, TEMPERATURE, RETURN_PENDING,
    /// RTV_PENDING or REFURBISH
    pub reason: String,
    #[serde(default)]
    pub note: Option<String>,
    /// Set by a recall (not from the API)
    #[serde(skip)]
    pub recall_id: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseDto {
    #[serde(default)]
    pub note: Option<String>,
}

fn clean_note(note: Option<&str>) -> FlowResult<Option<String>> {
    let note = note.map(str::trim).filter(|n| !n.is_empty());
    if note.is_some_and(|n| n.chars().count() > 512) {
        return Err(FlowError::Invalid("The note is at most 512 characters".to_string()));
    }
    Ok(note.map(str::to_string))
}

async fn scope_warehouse(conn: &mut SqliteConnection, table: &str, id: i64) -> FlowResult<Option<i64>> {
    let sql = match table {
        "lots" => "SELECT warehouse_id FROM lots WHERE id = ? AND active",
        "pallets" => "SELECT warehouse_id FROM pallets WHERE id = ? AND active",
        _ => "SELECT warehouse_id FROM storage_space WHERE id = ? AND active",
    };
    let w: Option<Option<i64>> = query_scalar(sql).bind(id).fetch_optional(&mut *conn).await?;
    Ok(w.flatten())
}

/// The lots a hold covers now (stock only).
async fn covered(conn: &mut SqliteConnection, hold_id: i64) -> FlowResult<Vec<ledger::LotSnapshot>> {
    let ids: Vec<i64> = query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT l.id FROM lot_holds_v v JOIN lots l ON l.id = v.lot_id WHERE v.hold_id = ? AND {STOCK_SQL} ORDER BY l.id"
    )))
    .bind(hold_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(ledger::snapshot(conn, &ids).await?)
}

/// Places a hold inside the caller's transaction and writes its HOLD ledger rows. The caller
/// commits, then calls [`after_placed`]. Returns the hold's id.
pub async fn place_in(conn: &mut SqliteConnection, dto: &HoldDto, qc_rule_id: Option<i64>, user_id: i64) -> FlowResult<i64> {
    let scope_type = dto.scope_type.trim().to_uppercase();
    let reason = dto.reason.trim().to_uppercase();
    if !REASONS.contains(&reason.as_str()) {
        return Err(FlowError::Invalid(format!("A hold reason is one of {}", REASONS.join(", "))));
    }
    let note = clean_note(dto.note.as_deref())?;
    let text = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let mut dates: (Option<String>, Option<String>, Option<String>) = (None, None, None);
    let (scope_id, sku, lot_code, warehouse_id) = match scope_type.as_str() {
        scope::LOT | scope::PALLET | scope::LOCATION => {
            let id = dto.scope_id.ok_or_else(|| FlowError::Invalid(format!("A {scope_type} hold needs scopeId")))?;
            let table = match scope_type.as_str() {
                scope::LOT => "lots",
                scope::PALLET => "pallets",
                _ => "storage_space",
            };
            let warehouse = scope_warehouse(conn, table, id).await?.ok_or_else(|| FlowError::NotFound(format!("{} {id}", scope_type.to_lowercase())))?;
            (Some(id), None, None, warehouse)
        }
        scope::SKU | scope::SKU_LOT_CODE => {
            let sku = text(&dto.sku).ok_or_else(|| FlowError::Invalid(format!("A {scope_type} hold needs sku")))?;
            let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(&sku).fetch_one(&mut *conn).await?;
            if !known {
                return Err(FlowError::NotFound(format!("Item {sku}")));
            }
            let lot_code = text(&dto.lot_code);
            if scope_type == scope::SKU_LOT_CODE && lot_code.is_none() {
                return Err(FlowError::Invalid("A SKU_LOT_CODE hold needs lotCode".to_string()));
            }
            (None, Some(sku), lot_code.filter(|_| scope_type == scope::SKU_LOT_CODE), dto.warehouse_id.unwrap_or(0).max(0))
        }
        scope::SKU_DATE_RANGE => {
            let sku = text(&dto.sku).ok_or_else(|| FlowError::Invalid("A SKU_DATE_RANGE hold needs sku".to_string()))?;
            let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(&sku).fetch_one(&mut *conn).await?;
            if !known {
                return Err(FlowError::NotFound(format!("Item {sku}")));
            }
            let field = text(&dto.date_field).map(|f| f.to_uppercase());
            if !matches!(field.as_deref(), Some("BEST_BY") | Some("RECEIVED")) {
                return Err(FlowError::Invalid("A SKU_DATE_RANGE hold needs dateField BEST_BY or RECEIVED".to_string()));
            }
            let day = |v: &Option<String>, what: &str| -> FlowResult<String> {
                let v = text(v).ok_or_else(|| FlowError::Invalid(format!("A SKU_DATE_RANGE hold needs {what}")))?;
                chrono::NaiveDate::parse_from_str(&v, "%Y-%m-%d").map(|d| d.to_string()).map_err(|_| FlowError::Invalid(format!("{what} is YYYY-MM-DD")))
            };
            let (from, to) = (day(&dto.date_from, "dateFrom")?, day(&dto.date_to, "dateTo")?);
            if to < from {
                return Err(FlowError::Invalid("dateTo is on or after dateFrom".to_string()));
            }
            dates = (field, Some(from), Some(to));
            (None, Some(sku), None, dto.warehouse_id.unwrap_or(0).max(0))
        }
        _ => return Err(FlowError::Invalid(format!("A hold's scopeType is one of {}", scope::ALL.join(", ")))),
    };
    let same: bool = query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory_holds WHERE status = 'ACTIVE' AND active AND scope_type = ? AND scope_id IS ? AND sku IS ? AND lot_code IS ?
            AND date_field IS ? AND date_from IS ? AND date_to IS ? AND warehouse_id = ? AND reason = ?)",
    )
    .bind(&scope_type)
    .bind(scope_id)
    .bind(&sku)
    .bind(&lot_code)
    .bind(&dates.0)
    .bind(&dates.1)
    .bind(&dates.2)
    .bind(warehouse_id)
    .bind(&reason)
    .fetch_one(&mut *conn)
    .await?;
    if same {
        return Err(FlowError::Conflict(format!("That stock is already on a {reason} hold")));
    }
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO inventory_holds (scope_type, scope_id, sku, lot_code, date_field, date_from, date_to, warehouse_id, reason, note, qc_rule_id, recall_id,
            placed_by, created_by, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&scope_type)
    .bind(scope_id)
    .bind(&sku)
    .bind(&lot_code)
    .bind(&dates.0)
    .bind(&dates.1)
    .bind(&dates.2)
    .bind(warehouse_id)
    .bind(&reason)
    .bind(&note)
    .bind(qc_rule_id)
    .bind(dto.recall_id)
    .bind(user_id)
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    // Putaways on their way to a location now on hold get another suggestion (KI-80)
    if scope_type == scope::LOCATION {
        query(
            "UPDATE work_tasks SET to_storage_id = NULL, zone = NULLIF(zone, (SELECT storage_region FROM storage_space WHERE id = ?)), updated_by = ?, updated_at = CURRENT_TIMESTAMP
             WHERE kind = 'PUTAWAY' AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND to_storage_id = ?",
        )
        .bind(scope_id)
        .bind(user_id)
        .bind(scope_id)
        .execute(&mut *conn)
        .await?;
    }
    let lots = covered(conn, id).await?;
    let cause = ledger::Cause::new(ledger::txn_type::HOLD, ledger::ref_type::HOLD, id, user_id).reason(&reason);
    let cause = match &note {
        Some(n) => cause.note(n.clone()),
        None => cause,
    };
    ledger::mark(conn, &cause, &lots).await?;
    Ok(id)
}

/// After a hold is committed: flags pending picks on the stock it now holds (exception
/// PICK_ON_HELD_STOCK) and sends `inventory.hold_placed`.
pub async fn after_placed(app: &AppState, id: i64) -> FlowResult<Hold> {
    let mut conn = app.pool.acquire().await?;
    let hold = find_hold(&mut conn, id).await?;
    let picks: Vec<(i64, i64, i64, String, i64)> = query_as(
        "SELECT p.id, p.load_id, COALESCE(l.warehouse_id, 0), l.sku, p.qty FROM picks p JOIN lots l ON l.id = p.lot_id
         WHERE p.status = 'PENDING' AND p.active AND p.lot_id IN (SELECT lot_id FROM lot_holds_v WHERE hold_id = ?)",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    drop(conn);
    for (pick_id, load_id, warehouse_id, sku, qty) in picks {
        let ex = ExceptionDto::new(
            format!("Pick {pick_id} of {qty} {sku} for load {load_id} is on stock now on hold ({}: {})", hold.reason, hold.scope_label),
            warehouse_id,
            ExceptionLevel::Error,
            ExceptionCode::PickOnHeldStock,
            pick_id,
        );
        add_unique_exception(ex, app).await?;
    }
    integrations::emit(app, event::HOLD_PLACED, serde_json::to_value(&hold).unwrap_or_default());
    Ok(hold)
}

/// Places a hold (MANAGE_QUALITY; the route checks).
pub async fn place(app: &AppState, dto: &HoldDto, user_id: i64) -> FlowResult<Hold> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let id = place_in(&mut trans, dto, None, user_id).await?;
    trans.commit().await?;
    after_placed(app, id).await
}

/// Releases an active hold inside the caller's transaction: RELEASE ledger rows for the lots it
/// covered, and its QC_OVERDUE exception closed. 409 if it isn't active.
pub async fn release_in(conn: &mut SqliteConnection, id: i64, note: Option<&str>, user_id: i64) -> FlowResult<()> {
    let note = clean_note(note)?;
    let hold = find_hold(conn, id).await?;
    let lots = covered(conn, id).await?;
    let done = query(
        "UPDATE inventory_holds SET status = 'RELEASED', released_by = ?, released_at = CURRENT_TIMESTAMP, release_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ? AND status = 'ACTIVE' AND active",
    )
    .bind(user_id)
    .bind(&note)
    .bind(user_id)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    if done.rows_affected() == 0 {
        return Err(FlowError::Conflict(format!("Hold {id} is already released")));
    }
    let cause = ledger::Cause::new(ledger::txn_type::RELEASE, ledger::ref_type::HOLD, id, user_id).reason(&hold.reason);
    let cause = match &note {
        Some(n) => cause.note(n.clone()),
        None => cause,
    };
    ledger::mark(conn, &cause, &lots).await?;
    let text = format!("Hold {id} released");
    query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE code = ? AND ref_id = ? AND status = 'NEW' AND active")
        .bind(&text)
        .bind(user_id)
        .bind(ExceptionCode::QcOverdue as i32)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    // Picks flagged because of it are fine again once nothing holds their lot.
    query(
        "UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE code = ? AND status = 'NEW' AND active
           AND ref_id IN (SELECT p.id FROM picks p WHERE NOT EXISTS (SELECT 1 FROM lot_holds_v v WHERE v.lot_id = p.lot_id))",
    )
    .bind(&text)
    .bind(user_id)
    .bind(ExceptionCode::PickOnHeldStock as i32)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Releases a hold (MANAGE_QUALITY; the route checks) and sends `inventory.hold_released`.
pub async fn release(app: &AppState, id: i64, note: Option<&str>, user_id: i64) -> FlowResult<Hold> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    release_in(&mut trans, id, note, user_id).await?;
    let hold = find_hold(&mut trans, id).await?;
    trans.commit().await?;
    integrations::emit(app, event::HOLD_RELEASED, serde_json::to_value(&hold).unwrap_or_default());
    Ok(hold)
}

/// The reasons each of these lots is held for (lots not held are left out).
pub async fn held_reasons(conn: &mut SqliteConnection, lot_ids: &[i64]) -> FlowResult<HashMap<i64, Vec<String>>> {
    let mut map: HashMap<i64, Vec<String>> = HashMap::new();
    if lot_ids.is_empty() {
        return Ok(map);
    }
    let rows: Vec<(i64, String)> = query_as("SELECT DISTINCT lot_id, reason FROM lot_holds_v WHERE instr(?, ',' || lot_id || ',') > 0 ORDER BY lot_id, reason")
        .bind(id_list(lot_ids))
        .fetch_all(&mut *conn)
        .await?;
    for (lot, reason) in rows {
        map.entry(lot).or_default().push(reason);
    }
    Ok(map)
}

/// 409 if any of these lots is held: held stock can't be `what` ("picked", "shipped", ...).
pub async fn refuse_held(conn: &mut SqliteConnection, lot_ids: &[i64], what: &str) -> FlowResult<()> {
    let held = held_reasons(conn, lot_ids).await?;
    let mut lots: Vec<_> = held.into_iter().collect();
    lots.sort();
    if let Some((lot, reasons)) = lots.first() {
        let more = if lots.len() > 1 { format!(" (and {} more lots)", lots.len() - 1) } else { String::new() };
        return Err(FlowError::Conflict(format!("Lot {lot} is on hold ({}){more}; held stock can't be {what}", reasons.join(", "))));
    }
    Ok(())
}

/// Whether a location takes no new stock because it is on hold itself (a quarantine location
/// still does). The same rule as `receiving::service::unfit_reason`.
pub async fn location_held(conn: &mut SqliteConnection, storage_id: i64) -> FlowResult<bool> {
    Ok(query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory_holds h JOIN storage_space s ON s.id = h.scope_id
           WHERE h.scope_type = 'LOCATION' AND h.scope_id = ? AND h.status = 'ACTIVE' AND h.active AND COALESCE(s.space_type, '') <> ?)",
    )
    .bind(storage_id)
    .bind(QUARANTINE)
    .fetch_one(&mut *conn)
    .await?)
}

/// The LOT, PALLET and LOCATION holds on these lots, as (lot, hold). Read it before stock changes
/// place, pallet or lot, and give it to [`keep_holds`] afterwards.
pub async fn place_holds(conn: &mut SqliteConnection, lot_ids: &[i64]) -> FlowResult<Vec<(i64, i64)>> {
    Ok(query_as(
        "SELECT DISTINCT lot_id, hold_id FROM lot_holds_v WHERE scope_type IN ('LOT', 'PALLET', 'LOCATION') AND instr(?, ',' || lot_id || ',') > 0 ORDER BY lot_id, hold_id",
    )
    .bind(id_list(lot_ids))
    .fetch_all(&mut *conn)
    .await?)
}

/// Stock can't shed a hold by leaving the held location or pallet, or by being split off a held
/// lot (KI-80): where a hold in `before` (from [`place_holds`]) no longer covers the stock, the
/// lot gets a hold of its own with the same reason. `moved` maps each lot to the lot its stock
/// is in now (itself, or the part split off).
pub async fn keep_holds(conn: &mut SqliteConnection, before: &[(i64, i64)], moved: &[(i64, i64)], user_id: i64) -> FlowResult<()> {
    for (from, to) in moved {
        for (_, hold_id) in before.iter().filter(|(lot, _)| lot == from) {
            let covered: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM lot_holds_v WHERE lot_id = ? AND hold_id = ?)").bind(to).bind(hold_id).fetch_one(&mut *conn).await?;
            if covered {
                continue;
            }
            let origin = format!("from the hold on {}", find_hold(&mut *conn, *hold_id).await?.scope_label);
            query(
                "INSERT INTO inventory_holds (scope_type, scope_id, warehouse_id, reason, note, status, qc_rule_id, recall_id, placed_by, placed_at, created_by, updated_by)
                 SELECT 'LOT', ?, h.warehouse_id, h.reason, CASE WHEN h.note IS NULL THEN ? ELSE h.note || ' (' || ? || ')' END, 'ACTIVE', h.qc_rule_id, h.recall_id,
                     h.placed_by, h.placed_at, ?, ?
                 FROM inventory_holds h WHERE h.id = ? AND h.status = 'ACTIVE' AND h.active
                   AND NOT EXISTS (SELECT 1 FROM inventory_holds o WHERE o.scope_type = 'LOT' AND o.scope_id = ? AND o.status = 'ACTIVE' AND o.active
                       AND o.reason = h.reason AND o.recall_id IS h.recall_id)",
            )
            .bind(to)
            .bind(&origin)
            .bind(&origin)
            .bind(user_id)
            .bind(user_id)
            .bind(hold_id)
            .bind(to)
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(())
}

/// Whether the warehouse has an active QUARANTINE location (held stock must go there if so).
pub async fn has_quarantine(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<bool> {
    Ok(query_scalar("SELECT EXISTS(SELECT 1 FROM storage_space WHERE warehouse_id = ? AND active AND space_type = ?)")
        .bind(warehouse_id)
        .bind(QUARANTINE)
        .fetch_one(&mut *conn)
        .await?)
}

/// Units of a SKU in a warehouse that are held (for a shortage's reason).
pub async fn held_units(conn: &mut SqliteConnection, warehouse_id: i64, sku: &str) -> FlowResult<i64> {
    Ok(query_scalar(
        "SELECT COALESCE(SUM(l.item_qty), 0) FROM lots l WHERE l.warehouse_id = ? AND l.sku = ? AND l.active AND l.status IN ('RECEIVED', 'STORED')
           AND EXISTS (SELECT 1 FROM lot_holds_v v WHERE v.lot_id = l.id)",
    )
    .bind(warehouse_id)
    .bind(sku)
    .fetch_one(&mut *conn)
    .await?)
}

// ------------------------------------------------------------------------------ QC rules

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct QcRule {
    #[serde(default)]
    pub id: i64,
    pub name: String,
    /// SKU, VENDOR (the item's preferred vendor) or ALL
    pub scope_type: String,
    #[serde(default)]
    pub sku: Option<String>,
    /// A company id
    #[serde(default)]
    pub vendor_id: Option<i64>,
    #[serde(default)]
    pub vendor_name: Option<String>,
    /// 0 = every warehouse
    #[serde(default)]
    pub warehouse_id: i64,
    /// Inspect this many units...
    #[serde(default)]
    pub sample_qty: Option<i64>,
    /// ...or this percentage of the lot (at least 1 unit)
    #[serde(default)]
    pub sample_pct: Option<i64>,
    /// What the inspector checks, one line each
    #[serde(default)]
    pub checklist: Vec<String>,
    /// HOLD: a failed lot stays held (QC_FAILED). REJECT: it is removed with a QUALITY_REJECT adjustment.
    #[serde(default = "hold_word")]
    pub on_fail: String,
    #[serde(default = "yes")]
    pub active: bool,
    /// RECEIPT (inspect on receipt, the default) or RETURN (the checklist of a return's
    /// disposition, design.md §18.2)
    #[serde(default = "receipt_word")]
    pub context: String,
}

fn receipt_word() -> String {
    RECEIPT_CONTEXT.to_string()
}

pub const RECEIPT_CONTEXT: &str = "RECEIPT";
pub const RETURN_CONTEXT: &str = "RETURN";

fn hold_word() -> String {
    "HOLD".to_string()
}

fn yes() -> bool {
    true
}

#[derive(FromRow)]
struct QcRuleRow {
    id: i64,
    name: String,
    scope_type: String,
    sku: Option<String>,
    vendor_id: Option<i64>,
    vendor_name: Option<String>,
    warehouse_id: i64,
    sample_qty: Option<i64>,
    sample_pct: Option<i64>,
    checklist: String,
    on_fail: String,
    active: bool,
    context: String,
}

impl From<QcRuleRow> for QcRule {
    fn from(r: QcRuleRow) -> Self {
        QcRule {
            id: r.id,
            name: r.name,
            scope_type: r.scope_type,
            sku: r.sku,
            vendor_id: r.vendor_id,
            vendor_name: r.vendor_name,
            warehouse_id: r.warehouse_id,
            sample_qty: r.sample_qty,
            sample_pct: r.sample_pct,
            checklist: serde_json::from_str(&r.checklist).unwrap_or_default(),
            on_fail: r.on_fail,
            active: r.active,
            context: r.context,
        }
    }
}

const RULE_SELECT: &str = "SELECT r.id, r.name, r.scope_type, r.sku, r.vendor_id, c.name AS vendor_name, r.warehouse_id, r.sample_qty, r.sample_pct,
        r.checklist, r.on_fail, r.active, r.context
    FROM qc_rules r LEFT JOIN companies c ON c.id = r.vendor_id";

pub async fn find_rules(conn: &mut SqliteConnection, include_inactive: bool) -> FlowResult<Vec<QcRule>> {
    let rows: Vec<QcRuleRow> = query_as(sqlx::AssertSqlSafe(format!("{RULE_SELECT} WHERE r.active OR ? ORDER BY r.active DESC, r.name, r.id")))
        .bind(include_inactive)
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows.into_iter().map(QcRule::from).collect())
}

async fn find_rule(conn: &mut SqliteConnection, id: i64) -> FlowResult<Option<QcRule>> {
    let row: Option<QcRuleRow> = query_as(sqlx::AssertSqlSafe(format!("{RULE_SELECT} WHERE r.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    Ok(row.map(QcRule::from))
}

/// Adds a rule (`id` None) or changes one.
pub async fn save_rule(conn: &mut SqliteConnection, id: Option<i64>, dto: &QcRule, user_id: i64) -> FlowResult<QcRule> {
    let name = dto.name.trim();
    if name.is_empty() || name.chars().count() > 128 {
        return Err(FlowError::Invalid("A QC rule needs a name of at most 128 characters".to_string()));
    }
    let scope_type = dto.scope_type.trim().to_uppercase();
    let (sku, vendor_id) = match scope_type.as_str() {
        "SKU" => {
            let sku = dto.sku.as_deref().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| FlowError::Invalid("A SKU rule needs sku".to_string()))?;
            let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(sku).fetch_one(&mut *conn).await?;
            if !known {
                return Err(FlowError::NotFound(format!("Item {sku}")));
            }
            (Some(sku.to_string()), None)
        }
        "VENDOR" => {
            let vendor = dto.vendor_id.ok_or_else(|| FlowError::Invalid("A VENDOR rule needs vendorId".to_string()))?;
            let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM companies WHERE id = ? AND active)").bind(vendor).fetch_one(&mut *conn).await?;
            if !known {
                return Err(FlowError::NotFound(format!("Company {vendor}")));
            }
            (None, Some(vendor))
        }
        "ALL" => (None, None),
        _ => return Err(FlowError::Invalid("A QC rule's scopeType is SKU, VENDOR or ALL".to_string())),
    };
    match (dto.sample_qty, dto.sample_pct) {
        (Some(q), None) if q > 0 => {}
        (None, Some(p)) if (1..=100).contains(&p) => {}
        _ => return Err(FlowError::Invalid("Give either sampleQty (above 0) or samplePct (1 to 100)".to_string())),
    }
    let checklist: Vec<String> = dto.checklist.iter().map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
    if checklist.is_empty() || checklist.len() > 30 || checklist.iter().any(|c| c.chars().count() > 200) {
        return Err(FlowError::Invalid("A checklist has 1 to 30 items of at most 200 characters".to_string()));
    }
    let mut seen = checklist.clone();
    seen.sort();
    seen.dedup();
    if seen.len() != checklist.len() {
        return Err(FlowError::Invalid("Checklist items must differ".to_string()));
    }
    let on_fail = dto.on_fail.trim().to_uppercase();
    if on_fail != "HOLD" && on_fail != "REJECT" {
        return Err(FlowError::Invalid("onFail is HOLD or REJECT".to_string()));
    }
    let context = dto.context.trim().to_uppercase();
    if context != RECEIPT_CONTEXT && context != RETURN_CONTEXT {
        return Err(FlowError::Invalid("A QC rule's context is RECEIPT or RETURN".to_string()));
    }
    let checklist = serde_json::to_string(&checklist).unwrap_or_else(|_| "[]".to_string());
    let id = match id {
        Some(id) => {
            let done = query(
                "UPDATE qc_rules SET name = ?, scope_type = ?, sku = ?, vendor_id = ?, warehouse_id = ?, sample_qty = ?, sample_pct = ?, checklist = ?, on_fail = ?,
                    active = ?, context = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
            )
            .bind(name)
            .bind(&scope_type)
            .bind(&sku)
            .bind(vendor_id)
            .bind(dto.warehouse_id.max(0))
            .bind(dto.sample_qty)
            .bind(dto.sample_pct)
            .bind(&checklist)
            .bind(&on_fail)
            .bind(dto.active)
            .bind(&context)
            .bind(user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
            if done.rows_affected() == 0 {
                return Err(FlowError::NotFound(format!("QC rule {id}")));
            }
            id
        }
        None => sqlx::query_scalar::<_, i64>(
            "INSERT INTO qc_rules (name, scope_type, sku, vendor_id, warehouse_id, sample_qty, sample_pct, checklist, on_fail, active, context, created_by, updated_by)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(name)
        .bind(&scope_type)
        .bind(&sku)
        .bind(vendor_id)
        .bind(dto.warehouse_id.max(0))
        .bind(dto.sample_qty)
        .bind(dto.sample_pct)
        .bind(&checklist)
        .bind(&on_fail)
        .bind(dto.active)
        .bind(&context)
        .bind(user_id)
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?
        ,
    };
    find_rule(conn, id).await?.ok_or_else(|| FlowError::NotFound(format!("QC rule {id}")))
}

/// The rule that applies to a receipt (context RECEIPT) or a return's disposition (RETURN) of
/// this SKU: SKU before VENDOR before ALL, and a warehouse's own rule before an every-warehouse
/// one.
pub async fn rule_for(conn: &mut SqliteConnection, warehouse_id: i64, sku: &str, context: &str) -> FlowResult<Option<QcRule>> {
    let row: Option<QcRuleRow> = query_as(sqlx::AssertSqlSafe(format!(
        "{RULE_SELECT} WHERE r.active AND r.context = ? AND r.warehouse_id IN (0, ?)
           AND ((r.scope_type = 'SKU' AND r.sku = ?)
             OR (r.scope_type = 'VENDOR' AND r.vendor_id = (SELECT prefered_vendor_id FROM items WHERE sku = ? AND active))
             OR r.scope_type = 'ALL')
         ORDER BY CASE r.scope_type WHEN 'SKU' THEN 0 WHEN 'VENDOR' THEN 1 ELSE 2 END, r.warehouse_id = 0, r.id LIMIT 1"
    )))
    .bind(context)
    .bind(warehouse_id)
    .bind(sku)
    .bind(sku)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(QcRule::from))
}

/// How many units to inspect from a lot of `qty`: the rule's quantity, or its percentage rounded
/// up; at least 1 and at most the lot.
pub fn sample_size(sample_qty: Option<i64>, sample_pct: Option<i64>, qty: i64) -> i64 {
    let n = match (sample_qty, sample_pct) {
        (Some(q), _) => q,
        (None, Some(p)) => (qty * p + 99) / 100,
        _ => 1,
    };
    n.max(1).min(qty.max(1))
}

/// QC on receipt: each received lot on the pallet that a rule covers gets a QC_PENDING hold.
/// Runs in the receiving transaction; returns the new holds' ids (pass them to [`after_placed`]).
pub async fn on_receipt(conn: &mut SqliteConnection, pallet_id: i64, user_id: i64) -> FlowResult<Vec<i64>> {
    let lots: Vec<(i64, i64, String, i64)> = query_as(
        "SELECT l.id, COALESCE(l.warehouse_id, 0), l.sku, l.item_qty FROM lots l
         WHERE l.pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) AND l.status = 'RECEIVED' AND l.active
           AND NOT EXISTS (SELECT 1 FROM lot_holds_v v WHERE v.lot_id = l.id AND v.reason IN ('QC_PENDING', 'QC_FAILED', 'DAMAGE')) ORDER BY l.id",
    )
    .bind(pallet_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut holds = Vec::new();
    for (lot_id, warehouse_id, sku, qty) in lots {
        if let Some(rule) = rule_for(conn, warehouse_id, &sku, RECEIPT_CONTEXT).await? {
            let sample = sample_size(rule.sample_qty, rule.sample_pct, qty);
            let dto = HoldDto {
                scope_type: scope::LOT.to_string(),
                scope_id: Some(lot_id),
                reason: QC_PENDING.to_string(),
                note: Some(format!("Inspect {sample} of {qty} per QC rule \"{}\"", rule.name)),
                ..Default::default()
            };
            holds.push(place_in(conn, &dto, Some(rule.id), user_id).await?);
        }
    }
    Ok(holds)
}

// ------------------------------------------------------------------------------ inspections

/// A lot waiting for its QC inspection.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct QcPending {
    pub hold_id: i64,
    pub lot_id: i64,
    pub lot_scan_code: Option<String>,
    pub pallet_id: Option<i64>,
    pub pallet_scan_code: Option<String>,
    pub sku: String,
    pub item_name: Option<String>,
    pub qty: i64,
    pub warehouse_id: i64,
    pub storage_name: Option<String>,
    pub waiting_since: DateTime<Utc>,
    /// Waiting longer than `qc_overdue_hours`
    pub overdue: bool,
    pub rule_id: Option<i64>,
    pub rule_name: Option<String>,
    /// Units to inspect
    pub sample_qty: i64,
    pub checklist: Vec<String>,
    /// HOLD or REJECT
    pub on_fail: String,
}

#[derive(FromRow)]
struct PendingRow {
    hold_id: i64,
    lot_id: i64,
    lot_scan_code: Option<String>,
    pallet_id: Option<i64>,
    pallet_scan_code: Option<String>,
    sku: String,
    item_name: Option<String>,
    qty: i64,
    warehouse_id: i64,
    storage_name: Option<String>,
    waiting_since: DateTime<Utc>,
    rule_id: Option<i64>,
    rule_name: Option<String>,
    sample_qty: Option<i64>,
    sample_pct: Option<i64>,
    checklist: Option<String>,
    on_fail: Option<String>,
}

/// The checklist used when a lot was put on QC_PENDING by hand (no rule).
const DEFAULT_CHECKLIST: &str = "Matches the paperwork and is undamaged";

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PendingFilter {
    pub warehouse_id: Option<i64>,
    pub pallet_id: Option<i64>,
    pub lot_id: Option<i64>,
}

pub async fn pending(app: &AppState, conn: &mut SqliteConnection, f: &PendingFilter) -> FlowResult<Vec<QcPending>> {
    let rows: Vec<PendingRow> = query_as(
        "SELECT h.id AS hold_id, l.id AS lot_id, l.scan_code AS lot_scan_code, l.pallet_id, p.scan_code AS pallet_scan_code, l.sku, i.name AS item_name,
                l.item_qty AS qty, COALESCE(l.warehouse_id, 0) AS warehouse_id, ss.name AS storage_name, h.placed_at AS waiting_since,
                r.id AS rule_id, r.name AS rule_name, r.sample_qty, r.sample_pct, r.checklist, r.on_fail
         FROM inventory_holds h JOIN lots l ON l.id = h.scope_id LEFT JOIN pallets p ON p.id = l.pallet_id LEFT JOIN items i ON i.sku = l.sku AND i.active
         LEFT JOIN storage_space ss ON ss.id = l.storage_id LEFT JOIN qc_rules r ON r.id = h.qc_rule_id
         WHERE h.status = 'ACTIVE' AND h.active AND h.scope_type = 'LOT' AND h.reason = 'QC_PENDING' AND l.active AND l.status IN ('RECEIVED', 'STORED')
           AND (? IS NULL OR l.warehouse_id = ?) AND (? IS NULL OR l.pallet_id = ?) AND (? IS NULL OR l.id = ?)
         ORDER BY h.placed_at, h.id",
    )
    .bind(f.warehouse_id)
    .bind(f.warehouse_id)
    .bind(f.pallet_id)
    .bind(f.pallet_id)
    .bind(f.lot_id)
    .bind(f.lot_id)
    .fetch_all(&mut *conn)
    .await?;
    let now = Utc::now();
    Ok(rows
        .into_iter()
        .map(|r| {
            let hours = app.get_setting_as_i64_or_default(r.warehouse_id, "qc_overdue_hours", 24);
            let checklist: Vec<String> = r.checklist.as_deref().and_then(|c| serde_json::from_str(c).ok()).unwrap_or_default();
            QcPending {
                hold_id: r.hold_id,
                lot_id: r.lot_id,
                lot_scan_code: r.lot_scan_code,
                pallet_id: r.pallet_id,
                pallet_scan_code: r.pallet_scan_code,
                sku: r.sku,
                item_name: r.item_name,
                qty: r.qty,
                warehouse_id: r.warehouse_id,
                storage_name: r.storage_name,
                overdue: r.waiting_since < now - chrono::Duration::hours(hours),
                waiting_since: r.waiting_since,
                rule_id: r.rule_id,
                rule_name: r.rule_name,
                sample_qty: sample_size(r.sample_qty, r.sample_pct, r.qty),
                checklist: if checklist.is_empty() { vec![DEFAULT_CHECKLIST.to_string()] } else { checklist },
                on_fail: r.on_fail.unwrap_or_else(hold_word),
            }
        })
        .collect())
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    /// The checklist item
    pub item: String,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InspectionDto {
    pub lot_id: i64,
    /// One per checklist item
    pub results: Vec<CheckResult>,
    #[serde(default)]
    pub note: Option<String>,
    /// For a failed REJECT rule: how many units to remove (default: the whole lot)
    #[serde(default)]
    pub reject_qty: Option<i64>,
    /// For a FULL serial-tracked item, when part of the lot is rejected: the units to remove
    #[serde(default)]
    pub reject_serials: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct QcInspection {
    pub id: i64,
    pub warehouse_id: i64,
    pub lot_id: i64,
    pub lot_scan_code: Option<String>,
    pub sku: String,
    pub hold_id: Option<i64>,
    pub qc_rule_id: Option<i64>,
    pub sample_qty: i64,
    pub results: Vec<CheckResult>,
    /// PASS or FAIL
    pub result: String,
    pub note: Option<String>,
    /// The QUALITY_REJECT adjustment a failed REJECT rule made
    pub adjustment_id: Option<i64>,
    pub inspected_by: i64,
    pub inspected_by_name: Option<String>,
    pub inspected_at: DateTime<Utc>,
    pub has_photo: bool,
}

#[derive(FromRow)]
struct InspectionRow {
    id: i64,
    warehouse_id: i64,
    lot_id: i64,
    lot_scan_code: Option<String>,
    sku: String,
    hold_id: Option<i64>,
    qc_rule_id: Option<i64>,
    sample_qty: i64,
    results: String,
    result: String,
    note: Option<String>,
    adjustment_id: Option<i64>,
    inspected_by: i64,
    inspected_by_name: Option<String>,
    inspected_at: DateTime<Utc>,
    has_photo: bool,
}

impl From<InspectionRow> for QcInspection {
    fn from(r: InspectionRow) -> Self {
        QcInspection {
            id: r.id,
            warehouse_id: r.warehouse_id,
            lot_id: r.lot_id,
            lot_scan_code: r.lot_scan_code,
            sku: r.sku,
            hold_id: r.hold_id,
            qc_rule_id: r.qc_rule_id,
            sample_qty: r.sample_qty,
            results: serde_json::from_str(&r.results).unwrap_or_default(),
            result: r.result,
            note: r.note,
            adjustment_id: r.adjustment_id,
            inspected_by: r.inspected_by,
            inspected_by_name: r.inspected_by_name,
            inspected_at: r.inspected_at,
            has_photo: r.has_photo,
        }
    }
}

const INSPECTION_SELECT: &str = "SELECT q.id, q.warehouse_id, q.lot_id, l.scan_code AS lot_scan_code, l.sku, q.hold_id, q.qc_rule_id, q.sample_qty,
        q.results, q.result, q.note, q.adjustment_id, q.inspected_by, u.first_name || ' ' || u.last_name AS inspected_by_name, q.inspected_at,
        q.photo_data IS NOT NULL AS has_photo
    FROM qc_inspections q JOIN lots l ON l.id = q.lot_id LEFT JOIN users u ON u.id = q.inspected_by WHERE q.active";

pub async fn find_inspection(conn: &mut SqliteConnection, id: i64) -> FlowResult<QcInspection> {
    let r: Option<InspectionRow> = query_as(sqlx::AssertSqlSafe(format!("{INSPECTION_SELECT} AND q.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    r.map(QcInspection::from).ok_or_else(|| FlowError::NotFound(format!("Inspection {id}")))
}

pub async fn find_inspections(conn: &mut SqliteConnection, warehouse_id: Option<i64>, lot_id: Option<i64>) -> FlowResult<Vec<QcInspection>> {
    let rows: Vec<InspectionRow> = query_as(sqlx::AssertSqlSafe(format!(
        "{INSPECTION_SELECT} AND (? IS NULL OR q.warehouse_id = ?) AND (? IS NULL OR q.lot_id = ?) ORDER BY q.inspected_at DESC, q.id DESC LIMIT 200"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(lot_id)
    .bind(lot_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(QcInspection::from).collect())
}

/// Records an inspection of a lot waiting for QC. A pass releases its QC_PENDING hold. A fail
/// keeps the lot held (now QC_FAILED); under a REJECT rule it also removes the stock with a
/// QUALITY_REJECT adjustment (which may itself wait for approval, §16.3).
pub async fn inspect(app: &AppState, dto: &InspectionDto, user_id: i64) -> FlowResult<QcInspection> {
    let note = clean_note(dto.note.as_deref())?;
    let mut conn = app.pool.acquire().await?;
    let waiting = pending(app, &mut conn, &PendingFilter { lot_id: Some(dto.lot_id), ..Default::default() }).await?;
    drop(conn);
    let p = waiting.into_iter().next().ok_or_else(|| FlowError::Invalid(format!("Lot {} isn't waiting for a QC inspection", dto.lot_id)))?;
    let mut answered: Vec<&str> = dto.results.iter().map(|r| r.item.trim()).collect();
    answered.sort();
    let mut expected: Vec<&str> = p.checklist.iter().map(String::as_str).collect();
    expected.sort();
    if answered != expected {
        return Err(FlowError::Invalid(format!("Answer each checklist item once: {}", p.checklist.join("; "))));
    }
    if dto.results.iter().any(|r| r.note.as_deref().is_some_and(|n| n.chars().count() > 512)) {
        return Err(FlowError::Invalid("A checklist note is at most 512 characters".to_string()));
    }
    let passed = dto.results.iter().all(|r| r.passed);
    let reject = !passed && p.on_fail == "REJECT";
    let reject_qty = if reject { dto.reject_qty.unwrap_or(p.qty) } else { 0 };
    if reject && !(1..=p.qty).contains(&reject_qty) {
        return Err(FlowError::Invalid(format!("rejectQty is 1 to {}", p.qty)));
    }
    let removal = crate::adjustments::service::AdjustmentDto {
        lot_id: p.lot_id,
        qty_delta: -reject_qty,
        reason_code: QUALITY_REJECT.to_string(),
        note: None,
        serials: dto.reject_serials.clone(),
    };
    if reject {
        // Checked first: the inspection is saved before its adjustment is asked for.
        let mut conn = app.pool.acquire().await?;
        crate::adjustments::service::check_serials(&mut conn, &removal, p.qty).await?;
    }

    let mut trans = crate::db::begin_write(&app.pool).await?;
    let results: Vec<CheckResult> = dto.results.iter().map(|r| CheckResult { item: r.item.trim().to_string(), passed: r.passed, note: r.note.clone() }).collect();
    let id = query(
        "INSERT INTO qc_inspections (warehouse_id, lot_id, hold_id, qc_rule_id, sample_qty, results, result, note, inspected_by, created_by, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(p.warehouse_id)
    .bind(p.lot_id)
    .bind(p.hold_id)
    .bind(p.rule_id)
    .bind(p.sample_qty)
    .bind(serde_json::to_string(&results).unwrap_or_else(|_| "[]".to_string()))
    .bind(if passed { "PASS" } else { "FAIL" })
    .bind(&note)
    .bind(user_id)
    .bind(user_id)
    .bind(user_id)
    .execute(&mut *trans)
    .await?
    .last_insert_rowid();
    if passed {
        release_in(&mut trans, p.hold_id, Some(&format!("QC passed (inspection {id})")), user_id).await?;
    } else {
        // The hold stays, now as a failed inspection; the QC queue no longer lists it.
        let claimed = query("UPDATE inventory_holds SET reason = ?, note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'ACTIVE' AND reason = ?")
            .bind(QC_FAILED)
            .bind(format!("Failed QC (inspection {id})"))
            .bind(user_id)
            .bind(p.hold_id)
            .bind(QC_PENDING)
            .execute(&mut *trans)
            .await?;
        if claimed.rows_affected() == 0 {
            return Err(FlowError::Conflict(format!("Lot {} was inspected by someone else", p.lot_id)));
        }
        let lots = ledger::snapshot(&mut trans, &[p.lot_id]).await?;
        let cause = ledger::Cause::new(ledger::txn_type::HOLD, ledger::ref_type::HOLD, p.hold_id, user_id).reason(QC_FAILED).note(format!("Failed QC (inspection {id})"));
        ledger::mark(&mut trans, &cause, &lots).await?;
        query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE code = ? AND ref_id = ? AND status = 'NEW' AND active")
            .bind(format!("Inspected (inspection {id})"))
            .bind(user_id)
            .bind(ExceptionCode::QcOverdue as i32)
            .bind(p.hold_id)
            .execute(&mut *trans)
            .await?;
    }
    trans.commit().await?;

    if passed {
        let mut conn = app.pool.acquire().await?;
        let hold = find_hold(&mut conn, p.hold_id).await?;
        integrations::emit(app, event::HOLD_RELEASED, serde_json::to_value(&hold).unwrap_or_default());
    }
    if reject {
        let adjustment = crate::adjustments::service::request(
            app,
            &crate::adjustments::service::AdjustmentDto { note: Some(format!("Failed QC inspection {id}")), ..removal },
            user_id,
        )
        .await?;
        query("UPDATE qc_inspections SET adjustment_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(adjustment.id).bind(user_id).bind(id).execute(&app.pool).await?;
    }
    let mut conn = app.pool.acquire().await?;
    find_inspection(&mut conn, id).await
}

pub const PHOTO_TYPES: [&str; 3] = ["image/jpeg", "image/png", "image/webp"];

pub async fn save_photo(conn: &mut SqliteConnection, id: i64, content_type: &str, data: &[u8], user_id: i64) -> FlowResult<()> {
    find_inspection(conn, id).await?;
    if !PHOTO_TYPES.contains(&content_type) {
        return Err(FlowError::Invalid(format!("A photo is {}", PHOTO_TYPES.join(", "))));
    }
    if data.is_empty() {
        return Err(FlowError::Invalid("The photo is empty".to_string()));
    }
    query("UPDATE qc_inspections SET photo_content_type = ?, photo_data = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(content_type)
        .bind(data)
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn find_photo(conn: &mut SqliteConnection, id: i64) -> FlowResult<(String, Vec<u8>)> {
    let p: Option<(Option<String>, Option<Vec<u8>>)> =
        query_as("SELECT photo_content_type, photo_data FROM qc_inspections WHERE id = ? AND active").bind(id).fetch_optional(&mut *conn).await?;
    match p {
        Some((Some(t), Some(d))) => Ok((t, d)),
        _ => Err(FlowError::NotFound(format!("A photo of inspection {id}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_sizes() {
        assert_eq!(sample_size(Some(5), None, 60), 5);
        assert_eq!(sample_size(Some(500), None, 60), 60, "never more than the lot");
        assert_eq!(sample_size(None, Some(10), 60), 6);
        assert_eq!(sample_size(None, Some(10), 61), 7, "rounded up");
        assert_eq!(sample_size(None, Some(1), 5), 1, "at least one");
        assert_eq!(sample_size(None, None, 0), 1);
    }

    #[test]
    fn id_lists_are_delimited() {
        assert_eq!(id_list(&[1, 22]), ",1,22,");
        assert_eq!(id_list(&[]), ",,");
    }
}
