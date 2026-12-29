//! Receiving with discrepancies (agent_docs/design.md §19.2): counted receipts, damaged stock
//! split onto a DAMAGE hold, unexpected stock, the receipt report built when a receiving load is
//! completed, and its email to the vendor.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::inventory::ledger;
use crate::loads::lot_status;

/// `receipt_reports.status`
pub mod status {
    pub const OPEN: &str = "OPEN";
    pub const SENT: &str = "SENT";
    pub const ACKNOWLEDGED: &str = "ACKNOWLEDGED";
    pub const ALL: [&str; 3] = [OPEN, SENT, ACKNOWLEDGED];
}

/// `receipt_reports.email_status`
pub mod email_status {
    pub const NONE: &str = "NONE";
    pub const PENDING: &str = "PENDING";
    pub const FAILED: &str = "FAILED";
    pub const SKIPPED: &str = "SKIPPED";
}

/// The `receipt_report_email` setting: when the report is emailed to the vendor.
pub mod email_when {
    pub const DISCREPANCY_ONLY: &str = "DISCREPANCY_ONLY";
    pub const ALWAYS: &str = "ALWAYS";
    pub const NEVER: &str = "NEVER";
}

/// The ledger reason on stock received that wasn't on the ASN.
pub const UNEXPECTED: &str = "UNEXPECTED";
/// The version of the report in `receipt.completed` and the API.
pub const SCHEMA_VERSION: i64 = 1;

fn text(value: Option<&str>, max: usize, what: &str) -> FlowResult<Option<String>> {
    let value = value.map(str::trim).filter(|v| !v.is_empty());
    if value.is_some_and(|v| v.chars().count() > max) {
        return Err(FlowError::Invalid(format!("The {what} is at most {max} characters")));
    }
    Ok(value.map(str::to_string))
}

/// A vendor company for a load: it must exist, be active and be a vendor.
pub async fn check_vendor(conn: &mut SqliteConnection, vendor: i64) -> FlowResult<()> {
    let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM companies WHERE id = ? AND is_vendor AND active)").bind(vendor).fetch_one(&mut *conn).await?;
    if !ok {
        return Err(FlowError::Invalid(format!("Company {vendor} isn't a vendor")));
    }
    Ok(())
}

// ------------------------------------------------------------------------------ counted receipts

/// What a pallet's receipt counted, lot by lot. Lots left out are received as expected.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReceiveDto {
    #[serde(default)]
    pub lots: Option<Vec<LotCountDto>>,
}

/// What arrived of one expected lot.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LotCountDto {
    pub lot_id: i64,
    /// Good units received
    pub qty_received: i64,
    /// Damaged units; they are split off onto their own lot, on a DAMAGE hold
    #[serde(default)]
    pub qty_damaged: i64,
    /// Why they are damaged (needed with `qtyDamaged`), e.g. "Crushed"
    #[serde(default)]
    pub damage_reason: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// For items tracked by serial from receipt (FULL): the serials that arrived, good and
    /// damaged. Not needed when every registered serial arrived.
    #[serde(default)]
    pub serials: Option<Vec<String>>,
    /// The damaged units' serials (FULL items with `qtyDamaged`)
    #[serde(default)]
    pub damaged_serials: Option<Vec<String>>,
}

/// A damaged lot split off by a receipt.
#[derive(Debug, Clone)]
pub struct Damaged {
    pub lot_id: i64,
    pub warehouse_id: i64,
    pub sku: String,
    pub qty: i64,
    pub reason: String,
    pub pallet_id: i64,
    pub load_id: i64,
}

/// What [`count_in`] did: the damaged lots to hold, and the lots counted at none (now REMOVED,
/// with no ledger row since they were never on hand).
#[derive(Debug, Clone, Default)]
pub struct CountOutcome {
    pub damaged: Vec<Damaged>,
    pub removed: Vec<i64>,
}

fn clean_serials(serials: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    serials.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && seen.insert(s.clone())).collect()
}

/// Removes EXPECTED serials that never arrived, with their events.
async fn drop_expected(conn: &mut SqliteConnection, ids: &[i64]) -> FlowResult<()> {
    for id in ids {
        query("DELETE FROM serial_events WHERE serial_id = ?").bind(id).execute(&mut *conn).await?;
        query("DELETE FROM serials WHERE id = ? AND status = 'EXPECTED'").bind(id).execute(&mut *conn).await?;
    }
    Ok(())
}

#[derive(FromRow)]
struct IncomingLot {
    id: i64,
    sku: String,
    item_qty: i64,
    scan_code: Option<String>,
    warehouse_id: i64,
    pallet_id: i64,
}

#[allow(clippy::too_many_arguments)]
async fn insert_line(
    conn: &mut SqliteConnection,
    load_id: i64,
    lot: &IncomingLot,
    received: i64,
    damaged: i64,
    reason: Option<&str>,
    damaged_lot: Option<i64>,
    note: Option<&str>,
    never_arrived: bool,
    user_id: i64,
) -> FlowResult<()> {
    query(
        "INSERT INTO receipt_lines (load_id, pallet_id, lot_id, warehouse_id, sku, lot_code, qty_expected, qty_received, qty_damaged, damage_reason,
            damaged_lot_id, note, never_arrived, received_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(lot_id) DO NOTHING",
    )
    .bind(load_id)
    .bind(lot.pallet_id)
    .bind(lot.id)
    .bind(lot.warehouse_id)
    .bind(&lot.sku)
    .bind(&lot.scan_code)
    .bind(lot.item_qty)
    .bind(received)
    .bind(damaged)
    .bind(reason)
    .bind(damaged_lot)
    .bind(note)
    .bind(never_arrived)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Applies a pallet's counts to its incoming lots, inside the receiving transaction and before
/// they are marked RECEIVED: a lot is set to the good units counted, damaged units are split onto
/// a lot of their own, a lot counted at none becomes REMOVED, and serials that didn't arrive are
/// dropped. Every incoming lot gets its receipt line (uncounted ones as expected).
#[allow(clippy::too_many_arguments)]
pub async fn count_in(
    conn: &mut SqliteConnection,
    app: &AppState,
    load_id: i64,
    pallet_id: i64,
    incoming: &[i64],
    counts: &[LotCountDto],
    transfer: bool,
    user_id: i64,
) -> FlowResult<CountOutcome> {
    if !counts.is_empty() && transfer {
        return Err(FlowError::Invalid("A transfer is received as it was shipped; counts aren't taken on transfer loads".to_string()));
    }
    // Already received (an offline replay, say): nothing to count, as without counts.
    if incoming.is_empty() {
        return Ok(CountOutcome::default());
    }
    let mut by_lot: HashMap<i64, &LotCountDto> = HashMap::new();
    for c in counts {
        if !incoming.contains(&c.lot_id) {
            return Err(FlowError::Invalid(format!("Lot {} isn't waiting to be received on pallet {pallet_id}", c.lot_id)));
        }
        if by_lot.insert(c.lot_id, c).is_some() {
            return Err(FlowError::Invalid(format!("Lot {} is counted twice", c.lot_id)));
        }
    }
    let mut outcome = CountOutcome::default();
    for &lot_id in incoming {
        let lot: IncomingLot = query_as("SELECT id, sku, item_qty, scan_code, COALESCE(warehouse_id, 0) AS warehouse_id, pallet_id FROM lots WHERE id = ?")
            .bind(lot_id)
            .fetch_one(&mut *conn)
            .await?;
        let Some(c) = by_lot.get(&lot_id) else {
            insert_line(conn, load_id, &lot, lot.item_qty, 0, None, None, None, false, user_id).await?;
            continue;
        };
        let (good, damaged) = (c.qty_received, c.qty_damaged);
        if good < 0 || damaged < 0 {
            return Err(FlowError::Invalid(format!("Lot {lot_id}: quantities can't be below 0")));
        }
        let reason = text(c.damage_reason.as_deref(), 64, "damage reason")?;
        if damaged > 0 && reason.is_none() {
            return Err(FlowError::Invalid(format!("Lot {lot_id}: say why the {damaged} units are damaged")));
        }
        let note = text(c.note.as_deref(), 512, "note")?;
        let total = good + damaged;
        if total > lot.item_qty {
            let over = total - lot.item_qty;
            let allowed = app.get_setting_as_i64_or_default(lot.warehouse_id, "receipt_over_pct", 0).max(0);
            if over * 100 > lot.item_qty * allowed {
                return Err(FlowError::Invalid(format!(
                    "Lot {lot_id} ({}): {total} counted is {over} more than the {} expected; receive {} here and record the rest as an unexpected item",
                    lot.sku,
                    lot.item_qty,
                    lot.item_qty
                )));
            }
        }

        // Serials (design.md §16.8): only the units that arrived keep theirs.
        let full = crate::serials::service::tracking_of(&mut *conn, &lot.sku).await? == crate::serials::service::tracking::FULL;
        let mut damaged_serial_ids: Vec<i64> = Vec::new();
        if full {
            let registered: Vec<(i64, String)> = query_as("SELECT id, serial FROM serials WHERE lot_id = ? AND status = 'EXPECTED' ORDER BY id")
                .bind(lot_id)
                .fetch_all(&mut *conn)
                .await?;
            let known: HashMap<&str, i64> = registered.iter().map(|(id, s)| (s.as_str(), *id)).collect();
            let arrived: Vec<String> = match &c.serials {
                Some(s) => clean_serials(s),
                None if registered.len() as i64 == total => registered.iter().map(|(_, s)| s.clone()).collect(),
                None => return Err(FlowError::Invalid(format!("Lot {lot_id} ({}): scan the serials of the {total} units that arrived", lot.sku))),
            };
            if arrived.len() as i64 != total {
                return Err(FlowError::Invalid(format!("Lot {lot_id} ({}): {total} units arrived but {} serials were scanned", lot.sku, arrived.len())));
            }
            if let Some(s) = arrived.iter().find(|s| !known.contains_key(s.as_str())) {
                return Err(FlowError::Invalid(format!("Serial {s} isn't registered on lot {lot_id}")));
            }
            if damaged > 0 {
                let bad = clean_serials(c.damaged_serials.as_deref().unwrap_or_default());
                if bad.len() as i64 != damaged {
                    return Err(FlowError::Invalid(format!("Lot {lot_id} ({}): scan the serials of the {damaged} damaged units", lot.sku)));
                }
                if let Some(s) = bad.iter().find(|s| !arrived.contains(s)) {
                    return Err(FlowError::Invalid(format!("Damaged serial {s} isn't among those that arrived")));
                }
                damaged_serial_ids = bad.iter().map(|s| known[s.as_str()]).collect();
            }
            let missing: Vec<i64> = registered.iter().filter(|(_, s)| !arrived.contains(s)).map(|(id, _)| *id).collect();
            drop_expected(conn, &missing).await?;
        }

        let mut damaged_lot = None;
        if damaged > 0 && good > 0 {
            let id = sqlx::query_scalar::<_, i64>(
                "INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, created_by, updated_by, unit_cost)
                 SELECT ?, warehouse_id, sku, item_best_by_date, ?, scan_code, pallet_id, ?, ?, unit_cost FROM lots WHERE id = ? RETURNING id",
            )
            .bind(lot_status::INCOMING)
            .bind(damaged)
            .bind(user_id)
            .bind(user_id)
            .bind(lot_id)
            .fetch_one(&mut *conn)
            .await?
            ;
            for serial in &damaged_serial_ids {
                query("UPDATE serials SET lot_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(id).bind(user_id).bind(serial).execute(&mut *conn).await?;
            }
            query("UPDATE lots SET item_qty = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(good).bind(user_id).bind(lot_id).execute(&mut *conn).await?;
            damaged_lot = Some(id);
        } else if damaged > 0 {
            // All of it is damaged: the lot itself goes on hold.
            query("UPDATE lots SET item_qty = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(damaged).bind(user_id).bind(lot_id).execute(&mut *conn).await?;
            damaged_lot = Some(lot_id);
        } else if good > 0 {
            query("UPDATE lots SET item_qty = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(good).bind(user_id).bind(lot_id).execute(&mut *conn).await?;
        } else {
            query("UPDATE lots SET status = ?, item_qty = 0, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(lot_status::REMOVED)
                .bind(user_id)
                .bind(lot_id)
                .execute(&mut *conn)
                .await?;
            outcome.removed.push(lot_id);
        }
        insert_line(conn, load_id, &lot, good, damaged, reason.as_deref(), damaged_lot, note.as_deref(), false, user_id).await?;
        if let Some(id) = damaged_lot {
            outcome.damaged.push(Damaged {
                lot_id: id,
                warehouse_id: lot.warehouse_id,
                sku: lot.sku.clone(),
                qty: damaged,
                reason: reason.clone().unwrap_or_default(),
                pallet_id: lot.pallet_id,
                load_id,
            });
        }
    }
    Ok(outcome)
}

/// Puts each damaged lot on a DAMAGE hold, inside the receiving transaction (after the lots are
/// RECEIVED). Returns the holds' ids, for `quality::service::after_placed`.
pub async fn hold_damaged(conn: &mut SqliteConnection, damaged: &[Damaged], user_id: i64) -> FlowResult<Vec<i64>> {
    let mut holds = Vec::new();
    for d in damaged {
        let dto = crate::quality::service::HoldDto {
            scope_type: crate::quality::service::scope::LOT.to_string(),
            scope_id: Some(d.lot_id),
            reason: crate::quality::service::DAMAGE.to_string(),
            note: Some(format!("Damaged on receipt (load {}): {}", d.load_id, d.reason)),
            ..Default::default()
        };
        holds.push(crate::quality::service::place_in(conn, &dto, None, user_id).await?);
    }
    Ok(holds)
}

/// After the receipt is committed: exception DAMAGED_ON_RECEIPT for each damaged lot.
pub async fn raise_damaged(app: &AppState, damaged: &[Damaged], user_id: i64) -> FlowResult<()> {
    for d in damaged {
        let pallet: String = query_scalar("SELECT scan_code FROM pallets WHERE id = ?").bind(d.pallet_id).fetch_one(&app.pool).await?;
        let photo: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM receipt_photos WHERE pallet_id = ?)").bind(d.pallet_id).fetch_one(&app.pool).await?;
        let ex = ExceptionDto::new(
            format!(
                "{} {} on pallet {pallet} of load {} arrived damaged ({}); lot {} is on a DAMAGE hold{}",
                d.qty,
                d.sku,
                d.load_id,
                d.reason,
                d.lot_id,
                if photo { ". The pallet has a photo" } else { "" }
            ),
            d.warehouse_id,
            ExceptionLevel::Warning,
            ExceptionCode::DamagedOnReceipt,
            d.lot_id,
        )
        .created_by(user_id);
        add_unique_exception(ex, app).await?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------ unexpected stock

/// Stock that arrived but wasn't on the ASN.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExtraDto {
    pub sku: String,
    /// In the item's base unit
    pub qty: i64,
    #[serde(default)]
    pub lot_code: Option<String>,
    #[serde(default)]
    pub best_by: Option<DateTime<Utc>>,
    /// The new pallet's scan code; absent makes one (`X-` + load + number)
    #[serde(default)]
    pub pallet_scan_code: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// For items tracked by serial from receipt (FULL): one per unit
    #[serde(default)]
    pub serials: Option<Vec<String>>,
}

/// The pallet and lot made for unexpected stock.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExtraResult {
    pub id: i64,
    pub pallet_id: i64,
    pub pallet_scan_code: String,
    pub lot_id: i64,
}

/// Receives stock that wasn't on the ASN onto a new pallet of an open receiving load: RECEIVE
/// rows with reason UNEXPECTED. Returns it and the QC holds placed (for `after_placed`).
pub async fn receive_extra(app: &AppState, load_id: i64, dto: &ExtraDto, user_id: i64) -> FlowResult<(ExtraResult, Vec<i64>)> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let load = crate::loads::find_load(load_id, &mut trans).await?;
    if load.load_type != crate::loads::status::RECEIVING {
        return Err(FlowError::Invalid(format!("Load {load_id} isn't a receiving load")));
    }
    let st: crate::loads::status::LoadStatus = load.status.parse().unwrap_or(crate::loads::status::LoadStatus::Scheduled);
    if st.is_final() {
        return Err(FlowError::Invalid(format!("Load {load_id} is {st}")));
    }
    let transfer: Option<i64> = query_scalar("SELECT transfer_id FROM loads WHERE id = ?").bind(load_id).fetch_one(&mut *trans).await?;
    if transfer.is_some() {
        return Err(FlowError::Invalid("A transfer is received as it was shipped; extras aren't recorded on transfer loads".to_string()));
    }
    let sku = dto.sku.trim();
    if dto.qty <= 0 {
        return Err(FlowError::Invalid("The quantity must be above 0".to_string()));
    }
    let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(sku).fetch_one(&mut *trans).await?;
    if !known {
        return Err(FlowError::Invalid(format!("Unknown SKU {sku}: add the item first")));
    }
    let note = text(dto.note.as_deref(), 512, "note")?;
    let lot_code = text(dto.lot_code.as_deref(), 64, "lot code")?;
    let code = match text(dto.pallet_scan_code.as_deref(), 64, "pallet scan code")? {
        Some(c) => c,
        None => {
            let n: i64 = query_scalar("SELECT COUNT(*) FROM receipt_extras WHERE load_id = ?").bind(load_id).fetch_one(&mut *trans).await?;
            let mut n = n + 1;
            loop {
                let c = format!("X-{load_id}-{n}");
                if !crate::loads::pallet_scan_code_in_use(&c, &mut trans).await? {
                    break c;
                }
                n += 1;
            }
        }
    };
    if crate::loads::pallet_scan_code_in_use(&code, &mut trans).await? {
        return Err(FlowError::Conflict(format!("Pallet {code} already exists")));
    }
    let pallet_id = sqlx::query_scalar::<_, i64>("INSERT INTO pallets (scan_code, load_id, warehouse_id, created_by, updated_by) VALUES (?, ?, ?, ?, ?) RETURNING id")
        .bind(&code)
        .bind(load_id)
        .bind(load.warehouse_id)
        .bind(user_id)
        .bind(user_id)
        .fetch_one(&mut *trans)
        .await?
        ;
    let lot_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(lot_status::RECEIVED)
    .bind(load.warehouse_id)
    .bind(sku)
    .bind(dto.best_by)
    .bind(dto.qty)
    .bind(&lot_code)
    .bind(pallet_id)
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *trans)
    .await?
    ;
    if crate::serials::service::tracking_of(&mut trans, sku).await? == crate::serials::service::tracking::FULL {
        let serials = clean_serials(dto.serials.as_deref().unwrap_or_default());
        if serials.len() as i64 != dto.qty {
            return Err(FlowError::Invalid(format!("{sku} is tracked by serial: scan the {} serials ({} scanned)", dto.qty, serials.len())));
        }
        let reg = crate::serials::service::RegisterSerialsDto { lot_id, serials };
        crate::serials::service::register(&mut trans, &reg, user_id).await?;
    }
    let after = ledger::snapshot(&mut trans, &[lot_id]).await?;
    let cause = ledger::Cause::new(ledger::txn_type::RECEIVE, ledger::ref_type::PALLET, pallet_id, user_id)
        .reason(UNEXPECTED)
        .note(format!("Load {load_id}: not on the ASN{}", note.as_deref().map(|n| format!(" ({n})")).unwrap_or_default()));
    ledger::record(&mut trans, &cause, &[], &after).await?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO receipt_extras (load_id, pallet_id, lot_id, warehouse_id, sku, qty, lot_code, best_by, note, created_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(load_id)
    .bind(pallet_id)
    .bind(lot_id)
    .bind(load.warehouse_id)
    .bind(sku)
    .bind(dto.qty)
    .bind(&lot_code)
    .bind(dto.best_by)
    .bind(&note)
    .bind(user_id)
    .fetch_one(&mut *trans)
    .await?
    ;
    query(
        "UPDATE loads SET status = CASE WHEN status IN ('SCHEDULED', 'IN_TRANSIT', 'AT_DOCK') THEN 'UNLOADING' ELSE status END,
            actual_delivery = COALESCE(actual_delivery, CURRENT_TIMESTAMP), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(user_id)
    .bind(load_id)
    .execute(&mut *trans)
    .await?;
    crate::appointments::service::on_load_status(&mut trans, load_id, "UNLOADING", user_id).await?;
    crate::yard::service::on_load_status(&mut trans, load_id, user_id).await?;
    let holds = crate::quality::service::on_receipt(&mut trans, pallet_id, user_id).await?;
    crate::tasks::floor::sync_floor_tasks(&mut trans, Some(load.warehouse_id), user_id).await?;
    trans.commit().await?;
    Ok((ExtraResult { id, pallet_id, pallet_scan_code: code, lot_id }, holds))
}

// ------------------------------------------------------------------------------ photos

pub async fn save_photo(conn: &mut SqliteConnection, load_id: i64, pallet_id: i64, content_type: &str, data: &[u8], user_id: i64) -> FlowResult<()> {
    let on_load: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM pallets WHERE id = ? AND load_id = ? AND active)").bind(pallet_id).bind(load_id).fetch_one(&mut *conn).await?;
    if !on_load {
        return Err(FlowError::NotFound(format!("Pallet {pallet_id} on load {load_id}")));
    }
    if !crate::quality::service::PHOTO_TYPES.contains(&content_type) {
        return Err(FlowError::Invalid(format!("A photo is {}", crate::quality::service::PHOTO_TYPES.join(", "))));
    }
    if data.is_empty() {
        return Err(FlowError::Invalid("The photo is empty".to_string()));
    }
    query(
        "INSERT INTO receipt_photos (pallet_id, load_id, content_type, data, created_by) VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(pallet_id) DO UPDATE SET content_type = excluded.content_type, data = excluded.data, created_by = excluded.created_by, created_at = CURRENT_TIMESTAMP",
    )
    .bind(pallet_id)
    .bind(load_id)
    .bind(content_type)
    .bind(data)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn find_photo(conn: &mut SqliteConnection, load_id: i64, pallet_id: i64) -> FlowResult<(String, Vec<u8>)> {
    let p: Option<(String, Vec<u8>)> = query_as("SELECT content_type, data FROM receipt_photos WHERE pallet_id = ? AND load_id = ?")
        .bind(pallet_id)
        .bind(load_id)
        .fetch_optional(&mut *conn)
        .await?;
    p.ok_or_else(|| FlowError::NotFound(format!("A photo of pallet {pallet_id} on load {load_id}")))
}

// ------------------------------------------------------------------------------ the report

/// How far off a line may be and still count as received as expected.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tolerance {
    /// Percent of the expected quantity; 0 means not used
    pub pct: i64,
    /// Units; 0 means not used
    pub units: i64,
}

impl Tolerance {
    /// Whether a difference of `diff` units on `expected` is tolerated: no difference, or within
    /// every tolerance that is set (at least one must be).
    pub fn allows(self, diff: i64, expected: i64) -> bool {
        let diff = diff.abs();
        if diff == 0 {
            return true;
        }
        if self.pct <= 0 && self.units <= 0 {
            return false;
        }
        (self.units <= 0 || diff <= self.units) && (self.pct <= 0 || diff * 100 <= expected * self.pct)
    }
}

/// One expected lot in the report.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportLine {
    pub pallet_id: i64,
    pub pallet_scan_code: String,
    pub lot_id: i64,
    pub sku: String,
    pub item_name: Option<String>,
    pub lot_code: Option<String>,
    pub expected: i64,
    /// Good units received
    pub received: i64,
    pub damaged: i64,
    pub damage_reason: Option<String>,
    pub damaged_lot_id: Option<i64>,
    pub note: Option<String>,
    /// The pallet never arrived
    pub never_arrived: bool,
    #[sqlx(skip)]
    pub short: i64,
    #[sqlx(skip)]
    pub over: i64,
    /// Within tolerance and nothing damaged
    #[sqlx(skip)]
    pub as_expected: bool,
}

/// Stock that arrived without being on the ASN.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportExtra {
    pub pallet_id: i64,
    pub pallet_scan_code: String,
    pub lot_id: i64,
    pub sku: String,
    pub item_name: Option<String>,
    pub qty: i64,
    pub lot_code: Option<String>,
    pub best_by: Option<DateTime<Utc>>,
    pub note: Option<String>,
}

/// A pallet's photo: `GET /api/loads/{loadId}/receive/{palletId}/photo`.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportPhoto {
    pub pallet_id: i64,
    pub pallet_scan_code: String,
}

/// The totals of a receipt.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub lines: i64,
    pub lines_as_expected: i64,
    pub units_expected: i64,
    pub units_received: i64,
    pub units_damaged: i64,
    pub units_short: i64,
    pub units_over: i64,
    pub units_extra: i64,
    /// A line is outside tolerance or damaged, or something unexpected arrived
    pub discrepancy: bool,
}

/// Fills in each line's short, over and as-expected, and adds up the totals.
pub fn summarize(lines: &mut [ReportLine], extras: &[ReportExtra], tolerance: Tolerance) -> Totals {
    let mut t = Totals::default();
    for l in lines.iter_mut() {
        let counted = l.received + l.damaged;
        l.short = (l.expected - counted).max(0);
        l.over = (counted - l.expected).max(0);
        l.as_expected = l.damaged == 0 && tolerance.allows(l.received - l.expected, l.expected);
        t.lines += 1;
        t.lines_as_expected += l.as_expected as i64;
        t.units_expected += l.expected;
        t.units_received += l.received;
        t.units_damaged += l.damaged;
        t.units_short += l.short;
        t.units_over += l.over;
    }
    t.units_extra = extras.iter().map(|e| e.qty).sum();
    t.discrepancy = t.lines_as_expected < t.lines || !extras.is_empty();
    t
}

/// A receiving load's receipt report.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptReport {
    pub schema_version: i64,
    pub id: i64,
    pub load_id: i64,
    pub reference_number: String,
    pub warehouse_id: i64,
    pub warehouse_name: Option<String>,
    pub vendor_company_id: Option<i64>,
    pub vendor_name: Option<String>,
    pub carrier_name: Option<String>,
    pub arrived_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    /// OPEN, SENT or ACKNOWLEDGED
    pub status: String,
    pub note: Option<String>,
    /// NONE, PENDING, SENT, FAILED or SKIPPED
    pub email_status: String,
    /// Why the email was skipped, or the last error
    pub email_note: Option<String>,
    pub sent_at: Option<DateTime<Utc>>,
    pub sent_to: Option<String>,
    pub acknowledged_at: Option<DateTime<Utc>>,
    pub totals: Totals,
    pub lines: Vec<ReportLine>,
    pub extras: Vec<ReportExtra>,
    pub photos: Vec<ReportPhoto>,
}

#[derive(FromRow)]
struct ReportRow {
    id: i64,
    load_id: i64,
    reference_number: String,
    warehouse_id: i64,
    warehouse_name: Option<String>,
    vendor_company_id: Option<i64>,
    vendor_name: Option<String>,
    carrier_name: Option<String>,
    arrived_at: Option<DateTime<Utc>>,
    completed_at: Option<DateTime<Utc>>,
    status: String,
    note: Option<String>,
    email_status: String,
    email_note: Option<String>,
    sent_at: Option<DateTime<Utc>>,
    sent_to: Option<String>,
    acknowledged_at: Option<DateTime<Utc>>,
}

fn tolerance(app: &AppState, warehouse_id: i64) -> Tolerance {
    Tolerance {
        pct: app.get_setting_as_i64_or_default(warehouse_id, "receipt_tolerance_pct", 0),
        units: app.get_setting_as_i64_or_default(warehouse_id, "receipt_tolerance_units", 0),
    }
}

async fn lines_and_extras(conn: &mut SqliteConnection, load_id: i64) -> FlowResult<(Vec<ReportLine>, Vec<ReportExtra>, Vec<ReportPhoto>)> {
    let lines: Vec<ReportLine> = query_as(
        "SELECT r.pallet_id, p.scan_code AS pallet_scan_code, r.lot_id, r.sku, i.name AS item_name, r.lot_code, r.qty_expected AS expected,
            r.qty_received AS received, r.qty_damaged AS damaged, r.damage_reason, r.damaged_lot_id, r.note, r.never_arrived
         FROM receipt_lines r JOIN pallets p ON p.id = r.pallet_id LEFT JOIN items i ON i.sku = r.sku
         WHERE r.load_id = ? ORDER BY p.scan_code, r.sku, r.lot_id",
    )
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;
    let extras: Vec<ReportExtra> = query_as(
        "SELECT x.pallet_id, p.scan_code AS pallet_scan_code, x.lot_id, x.sku, i.name AS item_name, x.qty, x.lot_code, x.best_by, x.note
         FROM receipt_extras x JOIN pallets p ON p.id = x.pallet_id LEFT JOIN items i ON i.sku = x.sku WHERE x.load_id = ? ORDER BY x.id",
    )
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;
    let photos: Vec<ReportPhoto> =
        query_as("SELECT f.pallet_id, p.scan_code AS pallet_scan_code FROM receipt_photos f JOIN pallets p ON p.id = f.pallet_id WHERE f.load_id = ? ORDER BY p.scan_code")
            .bind(load_id)
            .fetch_all(&mut *conn)
            .await?;
    Ok((lines, extras, photos))
}

/// The receipt report of a completed receiving load.
pub async fn find_report(conn: &mut SqliteConnection, app: &AppState, load_id: i64) -> FlowResult<ReceiptReport> {
    let row: Option<ReportRow> = query_as(
        "SELECT r.id, r.load_id, l.reference_number, r.warehouse_id, w.name AS warehouse_name, r.vendor_company_id, v.name AS vendor_name,
            c.name AS carrier_name, l.actual_delivery AS arrived_at, l.completed_at, r.status, r.note, r.email_status, r.email_note, r.sent_at, r.sent_to,
            r.acknowledged_at
         FROM receipt_reports r JOIN loads l ON l.id = r.load_id LEFT JOIN warehouses w ON w.id = r.warehouse_id
         LEFT JOIN companies v ON v.id = r.vendor_company_id LEFT JOIN companies c ON c.id = l.carrier_company_id
         WHERE r.load_id = ?",
    )
    .bind(load_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(r) = row else {
        return Err(FlowError::NotFound(format!("A receipt report for load {load_id} (it is made when a receiving load is completed)")));
    };
    let (mut lines, extras, photos) = lines_and_extras(conn, load_id).await?;
    let totals = summarize(&mut lines, &extras, tolerance(app, r.warehouse_id));
    Ok(ReceiptReport {
        schema_version: SCHEMA_VERSION,
        id: r.id,
        load_id: r.load_id,
        reference_number: r.reference_number,
        warehouse_id: r.warehouse_id,
        warehouse_name: r.warehouse_name,
        vendor_company_id: r.vendor_company_id,
        vendor_name: r.vendor_name,
        carrier_name: r.carrier_name,
        arrived_at: r.arrived_at,
        completed_at: r.completed_at,
        status: r.status,
        note: r.note,
        email_status: r.email_status,
        email_note: r.email_note,
        sent_at: r.sent_at,
        sent_to: r.sent_to,
        acknowledged_at: r.acknowledged_at,
        totals,
        lines,
        extras,
        photos,
    })
}

/// The address a vendor's receipt reports go to: its `receiving_report_email`, else its contact email.
pub async fn vendor_address(conn: &mut SqliteConnection, vendor: i64) -> FlowResult<(String, Option<String>)> {
    let row: Option<(String, Option<String>, Option<String>)> =
        query_as("SELECT name, receiving_report_email, contact_email FROM companies WHERE id = ?").bind(vendor).fetch_optional(&mut *conn).await?;
    let (name, report, contact) = row.unwrap_or_else(|| (format!("Company {vendor}"), None, None));
    let pick = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Ok((name, pick(report).or(pick(contact))))
}

/// Who the report goes to, or why it won't be sent.
async fn email_target(conn: &mut SqliteConnection, app: &AppState, vendor: Option<i64>) -> FlowResult<Result<String, String>> {
    let Some(vendor) = vendor else {
        return Ok(Err("The load has no vendor".to_string()));
    };
    let (name, address) = vendor_address(conn, vendor).await?;
    let Some(address) = address else {
        return Ok(Err(format!("{name} has no email address")));
    };
    if app.config.smtp_url.is_none() {
        return Ok(Err("Email isn't set up (SMTP_URL)".to_string()));
    }
    Ok(Ok(address))
}

/// When a receiving load is completed, inside its transaction: pallets never received are
/// recorded as short (their lots become REMOVED, with no ledger row), lots received before
/// counts were kept get their lines, and the report is built and its email queued. Returns
/// whether the email is to be sent now.
pub async fn on_complete(conn: &mut SqliteConnection, app: &AppState, load_id: i64, user_id: i64) -> FlowResult<bool> {
    // Completing with nothing received would report every pallet short: a truck that didn't come
    // is cancelled instead.
    let received: bool = query_scalar(
        "SELECT EXISTS(SELECT 1 FROM lots WHERE status <> 'INCOMING'
            AND pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id IN (SELECT id FROM pallets WHERE load_id = ?)))",
    )
    .bind(load_id)
    .fetch_one(&mut *conn)
    .await?;
    let pallets: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM pallets WHERE load_id = ?)").bind(load_id).fetch_one(&mut *conn).await?;
    if pallets && !received {
        return Err(FlowError::Invalid(format!("Nothing on load {load_id} is received yet: receive its pallets, or cancel the load if the truck didn't come")));
    }
    let never: Vec<IncomingLot> = query_as(
        "SELECT id, sku, item_qty, scan_code, COALESCE(warehouse_id, 0) AS warehouse_id, pallet_id FROM lots
         WHERE status = ? AND pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id IN (SELECT id FROM pallets WHERE load_id = ?)) ORDER BY id",
    )
    .bind(lot_status::INCOMING)
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;
    for lot in &never {
        insert_line(conn, load_id, lot, 0, 0, None, None, None, true, user_id).await?;
        let serials: Vec<i64> = query_scalar("SELECT id FROM serials WHERE lot_id = ? AND status = 'EXPECTED'").bind(lot.id).fetch_all(&mut *conn).await?;
        drop_expected(conn, &serials).await?;
        query("UPDATE lots SET status = ?, item_qty = 0, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(lot_status::REMOVED)
            .bind(user_id)
            .bind(lot.id)
            .execute(&mut *conn)
            .await?;
    }
    // Received before counts were kept (or by a path that kept none): as expected.
    let unlined: Vec<IncomingLot> = query_as(
        "SELECT l.id, l.sku, l.item_qty, l.scan_code, COALESCE(l.warehouse_id, 0) AS warehouse_id, l.pallet_id FROM lots l
         WHERE l.pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id IN (SELECT id FROM pallets WHERE load_id = ?))
           AND l.status <> 'REMOVED'
           AND NOT EXISTS (SELECT 1 FROM receipt_lines r WHERE r.lot_id = l.id OR r.damaged_lot_id = l.id)
           AND NOT EXISTS (SELECT 1 FROM receipt_extras x WHERE x.lot_id = l.id) ORDER BY l.id",
    )
    .bind(load_id)
    .fetch_all(&mut *conn)
    .await?;
    for lot in &unlined {
        insert_line(conn, load_id, lot, lot.item_qty, 0, None, None, None, false, user_id).await?;
    }

    let (warehouse_id, vendor): (i64, Option<i64>) = query_as("SELECT warehouse_id, vendor_company_id FROM loads WHERE id = ?").bind(load_id).fetch_one(&mut *conn).await?;
    let (mut lines, extras, _) = lines_and_extras(conn, load_id).await?;
    let t = summarize(&mut lines, &extras, tolerance(app, warehouse_id));
    let when = app.get_setting_as_string_or_default(warehouse_id, "receipt_report_email", email_when::DISCREPANCY_ONLY).to_ascii_uppercase();
    let wanted = when == email_when::ALWAYS || (when != email_when::NEVER && t.discrepancy);
    let (email, note, to) = if !wanted {
        (email_status::NONE, None, None)
    } else {
        match email_target(conn, app, vendor).await? {
            Ok(address) => (email_status::PENDING, None, Some(address)),
            Err(why) => (email_status::SKIPPED, Some(format!("Not emailed: {why}")), None),
        }
    };
    query(
        "INSERT INTO receipt_reports (load_id, warehouse_id, vendor_company_id, lines, lines_as_expected, units_expected, units_received, units_damaged,
            units_short, units_over, units_extra, discrepancy, email_status, email_note, sent_to, next_email_at, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, CASE WHEN ? = 'PENDING' THEN CURRENT_TIMESTAMP END, ?)
         ON CONFLICT(load_id) DO UPDATE SET lines = excluded.lines, lines_as_expected = excluded.lines_as_expected, units_expected = excluded.units_expected,
            units_received = excluded.units_received, units_damaged = excluded.units_damaged, units_short = excluded.units_short,
            units_over = excluded.units_over, units_extra = excluded.units_extra, discrepancy = excluded.discrepancy, updated_at = CURRENT_TIMESTAMP",
    )
    .bind(load_id)
    .bind(warehouse_id)
    .bind(vendor)
    .bind(t.lines)
    .bind(t.lines_as_expected)
    .bind(t.units_expected)
    .bind(t.units_received)
    .bind(t.units_damaged)
    .bind(t.units_short)
    .bind(t.units_over)
    .bind(t.units_extra)
    .bind(t.discrepancy)
    .bind(email)
    .bind(&note)
    .bind(&to)
    .bind(email)
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    Ok(email == email_status::PENDING)
}

/// After a receiving load's completion is committed: exception RECEIPT_DISCREPANCY when the
/// report found one, event `receipt.completed`, and the email (in the background).
pub async fn after_complete(app: &AppState, load_id: i64, send: bool, user_id: i64) -> FlowResult<()> {
    let mut conn = app.pool.acquire().await?;
    let report = find_report(&mut conn, app, load_id).await?;
    drop(conn);
    if report.totals.discrepancy {
        let t = &report.totals;
        let mut parts = Vec::new();
        if t.units_short > 0 {
            parts.push(format!("{} short", t.units_short));
        }
        if t.units_over > 0 {
            parts.push(format!("{} over", t.units_over));
        }
        if t.units_damaged > 0 {
            parts.push(format!("{} damaged", t.units_damaged));
        }
        if t.units_extra > 0 {
            parts.push(format!("{} not on the ASN", t.units_extra));
        }
        let ex = ExceptionDto::new(
            format!(
                "Load {load_id} ({}{}) was received with differences: {} of {} lines as expected; units {}",
                report.reference_number,
                report.vendor_name.as_deref().map(|v| format!(", {v}")).unwrap_or_default(),
                t.lines_as_expected,
                t.lines,
                if parts.is_empty() { "within tolerance".to_string() } else { parts.join(", ") }
            ),
            report.warehouse_id,
            ExceptionLevel::Warning,
            ExceptionCode::ReceiptDiscrepancy,
            load_id,
        )
        .created_by(user_id);
        add_unique_exception(ex, app).await?;
    }
    crate::integrations::emit(app, crate::integrations::event::RECEIPT_COMPLETED, serde_json::to_value(&report).unwrap_or_default());
    if send {
        let app = app.clone();
        tokio::spawn(async move {
            if let Err(e) = attempt(&app, load_id).await {
                warn!("The receipt report of load {load_id} wasn't emailed: {e}");
            }
        });
    }
    Ok(())
}

// ------------------------------------------------------------------------------ email

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn csv_field(s: &str) -> String {
    // Leading =, +, - or @ would be a formula in a spreadsheet.
    let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// The report as CSV: one row per expected lot, then one per unexpected item.
pub fn to_csv(r: &ReceiptReport) -> String {
    let mut out = String::from("type,pallet,sku,item,lot code,expected,received,damaged,short,over,damage reason,note\n");
    for l in &r.lines {
        let fields = [
            if l.never_arrived { "NEVER_ARRIVED".to_string() } else if l.as_expected { "AS_EXPECTED".to_string() } else { "DIFFERENT".to_string() },
            l.pallet_scan_code.clone(),
            l.sku.clone(),
            l.item_name.clone().unwrap_or_default(),
            l.lot_code.clone().unwrap_or_default(),
            l.expected.to_string(),
            l.received.to_string(),
            l.damaged.to_string(),
            l.short.to_string(),
            l.over.to_string(),
            l.damage_reason.clone().unwrap_or_default(),
            l.note.clone().unwrap_or_default(),
        ];
        out.push_str(&fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    for x in &r.extras {
        let fields = [
            "UNEXPECTED".to_string(),
            x.pallet_scan_code.clone(),
            x.sku.clone(),
            x.item_name.clone().unwrap_or_default(),
            x.lot_code.clone().unwrap_or_default(),
            "0".to_string(),
            x.qty.to_string(),
            "0".to_string(),
            "0".to_string(),
            // Stock not on the ASN counts under "not on the ASN" in the totals, not as over
            "0".to_string(),
            String::new(),
            x.note.clone().unwrap_or_default(),
        ];
        out.push_str(&fields.iter().map(|f| csv_field(f)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

/// The report as a printable HTML page (also the email's body).
pub fn to_html(r: &ReceiptReport) -> String {
    let t = &r.totals;
    let mut rows = String::new();
    for l in &r.lines {
        let style = if l.as_expected { "" } else { " style=\"background:#fff4e5\"" };
        rows.push_str(&format!(
            "<tr{style}><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td align=right>{}</td><td align=right>{}</td><td align=right>{}</td><td align=right>{}</td><td align=right>{}</td><td>{}</td></tr>\n",
            esc(&l.pallet_scan_code),
            esc(&l.sku),
            esc(l.item_name.as_deref().unwrap_or("")),
            esc(l.lot_code.as_deref().unwrap_or("")),
            l.expected,
            l.received,
            l.damaged,
            l.short,
            l.over,
            esc(&[if l.never_arrived { Some("Pallet never arrived") } else { None }, l.damage_reason.as_deref(), l.note.as_deref()].into_iter().flatten().collect::<Vec<_>>().join("; ")),
        ));
    }
    for x in &r.extras {
        rows.push_str(&format!(
            "<tr style=\"background:#fff4e5\"><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td align=right>0</td><td align=right>{}</td><td align=right>0</td><td align=right>0</td><td align=right>0</td><td>{}</td></tr>\n",
            esc(&x.pallet_scan_code),
            esc(&x.sku),
            esc(x.item_name.as_deref().unwrap_or("")),
            esc(x.lot_code.as_deref().unwrap_or("")),
            x.qty,
            esc(&format!("Not on the ASN{}", x.note.as_deref().map(|n| format!("; {n}")).unwrap_or_default())),
        ));
    }
    let photos = if r.photos.is_empty() {
        String::new()
    } else {
        format!(
            "<p>Photos were taken of pallets {}; ask us for them if you need them.</p>",
            esc(&r.photos.iter().map(|p| p.pallet_scan_code.clone()).collect::<Vec<_>>().join(", "))
        )
    };
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Receipt report: load {load}</title>\
<style>body{{font-family:sans-serif;font-size:14px}}table{{border-collapse:collapse}}td,th{{border:1px solid #ccc;padding:4px 8px}}th{{background:#f5f5f5;text-align:left}}</style></head><body>\
<h2>Receipt report: {reference}</h2>\
<p>Load {load} at {warehouse}{vendor}{carrier}. Arrived {arrived}, completed {completed}.</p>\
<p><b>{as_expected} of {lines} lines as expected.</b> Expected {expected} units: received {received}, damaged {damaged}, short {short}, over {over}, not on the ASN {extra}.</p>\
<table><tr><th>Pallet</th><th>SKU</th><th>Item</th><th>Lot</th><th>Expected</th><th>Received</th><th>Damaged</th><th>Short</th><th>Over</th><th>Notes</th></tr>\n{rows}</table>{photos}</body></html>",
        load = r.load_id,
        reference = esc(&r.reference_number),
        warehouse = esc(r.warehouse_name.as_deref().unwrap_or("the warehouse")),
        vendor = r.vendor_name.as_deref().map(|v| format!(", from {}", esc(v))).unwrap_or_default(),
        carrier = r.carrier_name.as_deref().map(|c| format!(", carrier {}", esc(c))).unwrap_or_default(),
        arrived = r.arrived_at.map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string()).unwrap_or("–".to_string()),
        completed = r.completed_at.map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string()).unwrap_or("–".to_string()),
        as_expected = t.lines_as_expected,
        lines = t.lines,
        expected = t.units_expected,
        received = t.units_received,
        damaged = t.units_damaged,
        short = t.units_short,
        over = t.units_over,
        extra = t.units_extra,
    )
}

fn to_text(r: &ReceiptReport) -> String {
    let t = &r.totals;
    let mut out = format!(
        "Receipt report: {} (load {})\n{} of {} lines as expected. Expected {} units: received {}, damaged {}, short {}, over {}, not on the ASN {}.\n\n",
        r.reference_number, r.load_id, t.lines_as_expected, t.lines, t.units_expected, t.units_received, t.units_damaged, t.units_short, t.units_over, t.units_extra
    );
    for l in r.lines.iter().filter(|l| !l.as_expected) {
        out.push_str(&format!(
            "- {} {} (pallet {}): expected {}, received {}, damaged {}{}\n",
            l.sku,
            l.lot_code.as_deref().unwrap_or(""),
            l.pallet_scan_code,
            l.expected,
            l.received,
            l.damaged,
            if l.never_arrived { ", pallet never arrived" } else { "" }
        ));
    }
    for x in &r.extras {
        out.push_str(&format!("- {} (pallet {}): {} not on the ASN\n", x.sku, x.pallet_scan_code, x.qty));
    }
    out.push_str("\nThe full report is attached as CSV.\n");
    out
}

fn max_attempts(app: &AppState) -> i64 {
    app.get_setting_as_i64_or_default(0, "webhook_max_attempts", 6).max(1)
}

/// One attempt at emailing a report that is PENDING: SENT (and the report SENT), or the next
/// try scheduled, or FAILED after `webhook_max_attempts`.
pub async fn attempt(app: &AppState, load_id: i64) -> Result<(), String> {
    let row: Option<(String, Option<String>, i64)> =
        query_as("SELECT email_status, sent_to, email_attempts FROM receipt_reports WHERE load_id = ?").bind(load_id).fetch_optional(&app.pool).await.map_err(|e| e.to_string())?;
    let Some((st, Some(to), attempts)) = row else { return Ok(()) };
    if st != email_status::PENDING {
        return Ok(());
    }
    let mut conn = app.pool.acquire().await.map_err(|e| e.to_string())?;
    let report = find_report(&mut conn, app, load_id).await.map_err(|e| format!("{e:?}"))?;
    drop(conn);
    let subject = format!(
        "Receipt report {}: {}",
        report.reference_number,
        if report.totals.discrepancy { "differences found" } else { "received as expected" }
    );
    let csv = to_csv(&report);
    let result = crate::notifications::send_email_with(
        app,
        &to,
        &subject,
        to_text(&report),
        Some(to_html(&report)),
        Some((format!("receipt-{}.csv", report.load_id), "text/csv", csv.into_bytes())),
    )
    .await;
    let attempts = attempts + 1;
    let done = match &result {
        Ok(()) => {
            info!("Emailed the receipt report of load {load_id} to {to}");
            query(
                "UPDATE receipt_reports SET email_status = 'SENT', email_attempts = ?, email_note = NULL, sent_at = CURRENT_TIMESTAMP, next_email_at = NULL,
                    status = CASE WHEN status = 'OPEN' THEN 'SENT' ELSE status END, updated_at = CURRENT_TIMESTAMP WHERE load_id = ?",
            )
            .bind(attempts)
            .bind(load_id)
            .execute(&app.pool)
            .await
        }
        Err(e) => {
            let dead = attempts >= max_attempts(app);
            query(
                "UPDATE receipt_reports SET email_status = ?, email_attempts = ?, email_note = ?,
                    next_email_at = CASE WHEN ? THEN NULL ELSE datetime('now', '+' || ? || ' seconds') END, updated_at = CURRENT_TIMESTAMP WHERE load_id = ?",
            )
            .bind(if dead { email_status::FAILED } else { email_status::PENDING })
            .bind(attempts)
            .bind(e.chars().take(500).collect::<String>())
            .bind(dead)
            .bind(crate::integrations::retry_delay_secs(attempts))
            .bind(load_id)
            .execute(&app.pool)
            .await
        }
    };
    if let Err(e) = done {
        warn!("Couldn't record the receipt email of load {load_id}: {e}");
    }
    result
}

/// Retries the report emails that are due. A loop in main runs it with the webhook outbox.
pub async fn deliver_due(app: &AppState) -> usize {
    let due: Vec<i64> = match query_scalar(
        "SELECT load_id FROM receipt_reports WHERE email_status = 'PENDING' AND datetime(next_email_at) <= datetime('now') ORDER BY id LIMIT 50",
    )
    .fetch_all(&app.pool)
    .await
    {
        Ok(d) => d,
        Err(e) => {
            warn!("Couldn't read the receipt emails due: {e}");
            return 0;
        }
    };
    for id in &due {
        if let Err(e) = attempt(app, *id).await {
            warn!("The receipt report of load {id} wasn't emailed: {e}");
        }
    }
    due.len()
}

/// The vendor of a load's report: the report's, else the load's (it may have been set since).
async fn report_vendor(conn: &mut SqliteConnection, load_id: i64) -> FlowResult<Option<i64>> {
    let vendor: Option<Option<i64>> = query_scalar("SELECT vendor_company_id FROM receipt_reports WHERE load_id = ?").bind(load_id).fetch_optional(&mut *conn).await?;
    let Some(vendor) = vendor else {
        return Err(FlowError::NotFound(format!("A receipt report for load {load_id}")));
    };
    Ok(match vendor {
        Some(v) => Some(v),
        None => query_scalar("SELECT vendor_company_id FROM loads WHERE id = ?").bind(load_id).fetch_one(&mut *conn).await?,
    })
}

/// Where a load's report would be emailed now, or why it can't be.
pub async fn email_target_for_load(conn: &mut SqliteConnection, app: &AppState, load_id: i64) -> FlowResult<Result<String, String>> {
    let vendor = report_vendor(conn, load_id).await?;
    email_target(conn, app, vendor).await
}

/// Sends the report to the vendor now (again): the Send button and exception action 270.
pub async fn send_now(app: &AppState, load_id: i64, user_id: i64) -> FlowResult<String> {
    let mut conn = app.pool.acquire().await?;
    let vendor = report_vendor(&mut conn, load_id).await?;
    let to = email_target(&mut conn, app, vendor).await?.map_err(|why| FlowError::Invalid(format!("The report can't be emailed: {why}")))?;
    query(
        "UPDATE receipt_reports SET vendor_company_id = ?, email_status = 'PENDING', email_attempts = 0, email_note = NULL, sent_to = ?,
            next_email_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE load_id = ?",
    )
    .bind(vendor)
    .bind(&to)
    .bind(user_id)
    .bind(load_id)
    .execute(&mut *conn)
    .await?;
    drop(conn);
    attempt(app, load_id).await.map_err(|e| FlowError::Upstream(format!("Emailing {to} failed: {e}; it will be tried again")))?;
    Ok(to)
}

/// Sets a report's status (and note). ACKNOWLEDGED resolves its RECEIPT_DISCREPANCY exception.
pub async fn set_status(app: &AppState, load_id: i64, to: &str, note: Option<&str>, user_id: i64) -> FlowResult<()> {
    let to = to.trim().to_ascii_uppercase();
    if !status::ALL.contains(&to.as_str()) {
        return Err(FlowError::Invalid(format!("A receipt report's status is one of {}", status::ALL.join(", "))));
    }
    let note = text(note, 512, "note")?;
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let changed = query(
        "UPDATE receipt_reports SET status = ?, note = COALESCE(?, note),
            acknowledged_by = CASE WHEN ? = 'ACKNOWLEDGED' THEN ? ELSE NULL END,
            acknowledged_at = CASE WHEN ? = 'ACKNOWLEDGED' THEN COALESCE(acknowledged_at, CURRENT_TIMESTAMP) ELSE NULL END,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE load_id = ?",
    )
    .bind(&to)
    .bind(&note)
    .bind(&to)
    .bind(user_id)
    .bind(&to)
    .bind(user_id)
    .bind(load_id)
    .execute(&mut *trans)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(FlowError::NotFound(format!("A receipt report for load {load_id}")));
    }
    if to == status::ACKNOWLEDGED {
        query(
            "UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
             WHERE code = ? AND ref_id = ? AND status = 'NEW' AND active",
        )
        .bind(format!("Receipt report acknowledged{}", note.as_deref().map(|n| format!(": {n}")).unwrap_or_default()))
        .bind(user_id)
        .bind(ExceptionCode::ReceiptDiscrepancy as i32)
        .bind(load_id)
        .execute(&mut *trans)
        .await?;
    }
    trans.commit().await?;
    Ok(())
}

// ------------------------------------------------------------------------------ lists and reports

/// A receipt report without its lines.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptReportSummary {
    pub id: i64,
    pub load_id: i64,
    pub reference_number: String,
    pub warehouse_id: i64,
    pub vendor_company_id: Option<i64>,
    pub vendor_name: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
    pub lines: i64,
    pub lines_as_expected: i64,
    pub units_expected: i64,
    pub units_received: i64,
    pub units_damaged: i64,
    pub units_short: i64,
    pub units_over: i64,
    pub units_extra: i64,
    pub discrepancy: bool,
    pub status: String,
    pub email_status: String,
    pub sent_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default)]
pub struct ReportFilter {
    pub warehouse_id: Option<i64>,
    pub vendor_id: Option<i64>,
    /// UTC days, inclusive, by completion
    pub from: Option<String>,
    pub to: Option<String>,
    pub discrepancy_only: bool,
}

pub async fn find_reports(conn: &mut SqliteConnection, f: &ReportFilter) -> FlowResult<Vec<ReceiptReportSummary>> {
    Ok(query_as(
        "SELECT r.id, r.load_id, l.reference_number, r.warehouse_id, r.vendor_company_id, v.name AS vendor_name, l.completed_at, r.lines, r.lines_as_expected,
            r.units_expected, r.units_received, r.units_damaged, r.units_short, r.units_over, r.units_extra, r.discrepancy, r.status, r.email_status, r.sent_at
         FROM receipt_reports r JOIN loads l ON l.id = r.load_id LEFT JOIN companies v ON v.id = r.vendor_company_id
         WHERE (? IS NULL OR r.warehouse_id = ?) AND (? IS NULL OR r.vendor_company_id = ?)
           AND (? IS NULL OR date(r.created_at) >= date(?)) AND (? IS NULL OR date(r.created_at) <= date(?))
           AND (NOT ? OR r.discrepancy)
         ORDER BY r.created_at DESC, r.id DESC LIMIT 500",
    )
    .bind(f.warehouse_id)
    .bind(f.warehouse_id)
    .bind(f.vendor_id)
    .bind(f.vendor_id)
    .bind(&f.from)
    .bind(&f.from)
    .bind(&f.to)
    .bind(&f.to)
    .bind(f.discrepancy_only)
    .fetch_all(&mut *conn)
    .await?)
}

/// A vendor's receipts in a month.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorAccuracy {
    pub vendor_company_id: Option<i64>,
    pub vendor_name: String,
    /// YYYY-MM
    pub month: String,
    pub shipments: i64,
    /// Shipments with no difference
    pub shipments_as_expected: i64,
    pub lines: i64,
    pub lines_as_expected: i64,
    pub units_expected: i64,
    pub units_received: i64,
    pub units_short: i64,
    pub units_over: i64,
    pub units_damaged: i64,
    pub units_extra: i64,
    /// Lines as expected, in percent of lines (100 with no lines)
    #[sqlx(skip)]
    pub line_accuracy_pct: f64,
}

pub async fn vendor_accuracy(conn: &mut SqliteConnection, warehouse_id: Option<i64>, from: Option<&str>, to: Option<&str>) -> FlowResult<Vec<VendorAccuracy>> {
    let mut rows: Vec<VendorAccuracy> = query_as(
        "SELECT r.vendor_company_id, COALESCE(v.name, 'No vendor') AS vendor_name, strftime('%Y-%m', r.created_at) AS month,
            COUNT(*) AS shipments, SUM(NOT r.discrepancy) AS shipments_as_expected, SUM(r.lines) AS lines, SUM(r.lines_as_expected) AS lines_as_expected,
            SUM(r.units_expected) AS units_expected, SUM(r.units_received) AS units_received, SUM(r.units_short) AS units_short,
            SUM(r.units_over) AS units_over, SUM(r.units_damaged) AS units_damaged, SUM(r.units_extra) AS units_extra
         FROM receipt_reports r LEFT JOIN companies v ON v.id = r.vendor_company_id
         WHERE (? IS NULL OR r.warehouse_id = ?) AND (? IS NULL OR date(r.created_at) >= date(?)) AND (? IS NULL OR date(r.created_at) <= date(?))
         GROUP BY r.vendor_company_id, month ORDER BY month DESC, vendor_name",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(from)
    .bind(from)
    .bind(to)
    .bind(to)
    .fetch_all(&mut *conn)
    .await?;
    for r in rows.iter_mut() {
        r.line_accuracy_pct = if r.lines == 0 { 100.0 } else { (r.lines_as_expected as f64 * 1000.0 / r.lines as f64).round() / 10.0 };
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(expected: i64, received: i64, damaged: i64) -> ReportLine {
        ReportLine {
            pallet_id: 1,
            pallet_scan_code: "P".into(),
            lot_id: 1,
            sku: "S".into(),
            item_name: None,
            lot_code: None,
            expected,
            received,
            damaged,
            damage_reason: None,
            damaged_lot_id: None,
            note: None,
            never_arrived: false,
            short: 0,
            over: 0,
            as_expected: false,
        }
    }

    #[test]
    fn tolerance_needs_every_limit_that_is_set() {
        let none = Tolerance::default();
        assert!(none.allows(0, 10));
        assert!(!none.allows(1, 100));
        let pct = Tolerance { pct: 5, units: 0 };
        assert!(pct.allows(-5, 100) && !pct.allows(6, 100));
        let both = Tolerance { pct: 5, units: 2 };
        assert!(both.allows(2, 100) && !both.allows(3, 100) && !both.allows(2, 10));
    }

    #[test]
    fn totals_count_short_over_damaged_and_extras() {
        let mut lines = vec![line(10, 10, 0), line(10, 7, 1), line(10, 12, 0), line(5, 0, 0)];
        let t = summarize(&mut lines, &[], Tolerance::default());
        assert_eq!((t.lines, t.lines_as_expected, t.units_expected, t.units_received), (4, 1, 35, 29));
        assert_eq!((t.units_damaged, t.units_short, t.units_over, t.discrepancy), (1, 7, 2, true));
        assert_eq!((lines[1].short, lines[2].over, lines[3].short), (2, 2, 5));

        let mut ok = vec![line(10, 10, 0)];
        assert!(!summarize(&mut ok, &[], Tolerance::default()).discrepancy);
        let extra = ReportExtra { pallet_id: 2, pallet_scan_code: "X".into(), lot_id: 2, sku: "S".into(), item_name: None, qty: 3, lot_code: None, best_by: None, note: None };
        let t = summarize(&mut ok, &[extra], Tolerance::default());
        assert_eq!((t.units_extra, t.discrepancy), (3, true));
    }

    #[test]
    fn csv_fields_are_quoted_and_formulas_defused() {
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("=SUM(A1)"), "'=SUM(A1)");
        assert_eq!(csv_field("plain"), "plain");
    }
}
