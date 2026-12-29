//! Returns inspection and disposition (agent_docs/design.md §18.2).
//!
//! A returned lot waits on its RETURN_PENDING hold until someone decides what happens to it. The
//! quantity may be split across dispositions; each part decided is split off as its own lot
//! (which takes the hold with it), then:
//! - RESTOCK releases the hold, optionally re-SKU'd to a graded item (decision D3);
//! - QUARANTINE swaps the hold to DAMAGE or INVESTIGATION;
//! - REFURBISH swaps it to REFURBISH, with a move task to the refurbish location if there is one;
//! - RETURN_TO_VENDOR swaps it to RTV_PENDING for a vendor return (§18.3);
//! - DISPOSE keeps it held and posts a RETURN_SCRAP adjustment, which may wait for approval.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::ExceptionCode;
use crate::integrations::{self, event};
use crate::inventory::ledger;
use crate::quality::service::{CheckResult, DAMAGE};

use super::rma::RETURN_PENDING;
use super::{clean, SCHEMA_VERSION};

pub const RESTOCK: &str = "RESTOCK";
pub const QUARANTINE: &str = "QUARANTINE";
pub const REFURBISH: &str = "REFURBISH";
pub const RETURN_TO_VENDOR: &str = "RETURN_TO_VENDOR";
pub const DISPOSE: &str = "DISPOSE";
pub const DISPOSITIONS: [&str; 5] = [RESTOCK, QUARANTINE, REFURBISH, RETURN_TO_VENDOR, DISPOSE];
/// Hold reasons from a disposition.
pub const RTV_PENDING: &str = "RTV_PENDING";
pub const REFURBISH_HOLD: &str = "REFURBISH";
/// The adjustment reason DISPOSE posts.
pub const RETURN_SCRAP: &str = "RETURN_SCRAP";
/// The location type for refurbish work (optional).
pub const REFURBISH_SPACE: &str = "REFURBISH";
/// The QC rule context for return inspections.
pub const RETURN_CONTEXT: &str = "RETURN";

/// A returned lot waiting for its disposition.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnPending {
    pub lot_id: i64,
    pub hold_id: i64,
    pub lot_code: Option<String>,
    pub pallet_id: Option<i64>,
    pub pallet_scan_code: Option<String>,
    pub storage_name: Option<String>,
    pub warehouse_id: i64,
    pub sku: String,
    pub item_name: Option<String>,
    pub qty: i64,
    pub rma_id: i64,
    pub rma_number: String,
    /// CUSTOMER or RECALL: a recall's returns are never restocked
    pub rma_type: String,
    pub receipt_id: i64,
    pub line_number: i64,
    pub return_reason: String,
    /// SEALED, OPENED or DAMAGED
    pub condition: String,
    pub customer_name: Option<String>,
    pub received_at: DateTime<Utc>,
    /// Waiting longer than `return_disposition_overdue_hours`
    pub overdue: bool,
    /// The lot it shipped from isn't known
    pub origin_unknown: bool,
    /// The return-context QC rule that applies, if any: its checklist must be answered
    pub rule_name: Option<String>,
    pub checklist: Vec<String>,
    /// Graded items it may be restocked as
    pub graded_skus: Vec<String>,
    /// The item's preferred vendor, the default for RETURN_TO_VENDOR
    pub vendor_id: Option<i64>,
    pub vendor_name: Option<String>,
    /// Can it be restocked? (not a recall's return, nor under a recall hold)
    pub can_restock: bool,
    /// The serials in the lot
    pub serials: Vec<String>,
}

#[derive(FromRow)]
struct PendingRow {
    lot_id: i64,
    hold_id: i64,
    lot_code: Option<String>,
    pallet_id: Option<i64>,
    pallet_scan_code: Option<String>,
    storage_name: Option<String>,
    warehouse_id: i64,
    sku: String,
    item_name: Option<String>,
    qty: i64,
    rma_id: i64,
    rma_number: String,
    rma_type: String,
    receipt_id: i64,
    line_number: i64,
    return_reason: String,
    condition: String,
    customer_name: Option<String>,
    received_at: DateTime<Utc>,
    origin_unknown: bool,
    vendor_id: Option<i64>,
    vendor_name: Option<String>,
    recalled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PendingFilter {
    pub warehouse_id: Option<i64>,
    pub lot_id: Option<i64>,
    pub pallet_scan_code: Option<String>,
}

/// Lots on a RETURN_PENDING hold, oldest first, with what to check.
pub async fn pending(app: &AppState, conn: &mut SqliteConnection, f: &PendingFilter) -> FlowResult<Vec<ReturnPending>> {
    let rows: Vec<PendingRow> = query_as(
        "SELECT l.id AS lot_id, h.id AS hold_id, l.scan_code AS lot_code, l.pallet_id, p.scan_code AS pallet_scan_code, ss.name AS storage_name,
                COALESCE(l.warehouse_id, 0) AS warehouse_id, l.sku, i.name AS item_name, l.item_qty AS qty, r.id AS rma_id, r.rma_number, r.rma_type,
                x.id AS receipt_id, rl.line_number, rl.return_reason, x.condition, COALESCE(c.name, o.ship_to_name) AS customer_name, x.received_at,
                x.original_lot_id IS NULL AS origin_unknown, i.prefered_vendor_id AS vendor_id, v.name AS vendor_name,
                EXISTS (SELECT 1 FROM lot_holds_v hv WHERE hv.lot_id = l.id AND hv.reason = 'RECALL') AS recalled
         FROM inventory_holds h JOIN lots l ON l.id = h.scope_id JOIN rma_receipts x ON x.id = l.rma_receipt_id JOIN rma_lines rl ON rl.id = x.rma_line_id
         JOIN rmas r ON r.id = rl.rma_id LEFT JOIN orders o ON o.id = r.order_id LEFT JOIN companies c ON c.id = r.customer_id
         LEFT JOIN pallets p ON p.id = l.pallet_id LEFT JOIN storage_space ss ON ss.id = l.storage_id
         LEFT JOIN items i ON i.sku = l.sku LEFT JOIN companies v ON v.id = i.prefered_vendor_id
         WHERE h.status = 'ACTIVE' AND h.active AND h.scope_type = 'LOT' AND h.reason = 'RETURN_PENDING' AND l.active AND l.status IN ('RECEIVED', 'STORED')
           AND (? IS NULL OR l.warehouse_id = ?) AND (? IS NULL OR l.id = ?) AND (? IS NULL OR p.scan_code = ?)
         ORDER BY h.placed_at, h.id",
    )
    .bind(f.warehouse_id)
    .bind(f.warehouse_id)
    .bind(f.lot_id)
    .bind(f.lot_id)
    .bind(&f.pallet_scan_code)
    .bind(&f.pallet_scan_code)
    .fetch_all(&mut *conn)
    .await?;
    let now = Utc::now();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let rule = crate::quality::service::rule_for(&mut *conn, r.warehouse_id, &r.sku, RETURN_CONTEXT).await?;
        let graded_skus: Vec<String> = query_scalar("SELECT sku FROM items WHERE graded_from_sku = ? AND active ORDER BY sku").bind(&r.sku).fetch_all(&mut *conn).await?;
        let serials: Vec<String> = query_scalar("SELECT serial FROM serials WHERE lot_id = ? ORDER BY serial").bind(r.lot_id).fetch_all(&mut *conn).await?;
        let hours = app.get_setting_as_i64_or_default(r.warehouse_id, "return_disposition_overdue_hours", 48);
        out.push(ReturnPending {
            overdue: r.received_at < now - chrono::Duration::hours(hours),
            can_restock: r.rma_type != super::rma::kind::RECALL && !r.recalled,
            rule_name: rule.as_ref().map(|r| r.name.clone()),
            checklist: rule.map(|r| r.checklist).unwrap_or_default(),
            graded_skus,
            serials,
            lot_id: r.lot_id,
            hold_id: r.hold_id,
            lot_code: r.lot_code,
            pallet_id: r.pallet_id,
            pallet_scan_code: r.pallet_scan_code,
            storage_name: r.storage_name,
            warehouse_id: r.warehouse_id,
            sku: r.sku,
            item_name: r.item_name,
            qty: r.qty,
            rma_id: r.rma_id,
            rma_number: r.rma_number,
            rma_type: r.rma_type,
            receipt_id: r.receipt_id,
            line_number: r.line_number,
            return_reason: r.return_reason,
            condition: r.condition,
            customer_name: r.customer_name,
            received_at: r.received_at,
            origin_unknown: r.origin_unknown,
            vendor_id: r.vendor_id,
            vendor_name: r.vendor_name,
        });
    }
    Ok(out)
}

/// One part of a lot's quantity and what happens to it.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DispositionLineDto {
    /// Base units
    pub qty: i64,
    /// RESTOCK, QUARANTINE, REFURBISH, RETURN_TO_VENDOR or DISPOSE
    pub disposition: String,
    /// RESTOCK: re-SKU to this graded item (one whose gradedFromSku is the lot's SKU)
    #[serde(default)]
    pub graded_sku: Option<String>,
    /// RETURN_TO_VENDOR: the vendor (the item's preferred vendor when left out)
    #[serde(default)]
    pub vendor_id: Option<i64>,
    /// QUARANTINE: DAMAGE (the default) or INVESTIGATION
    #[serde(default)]
    pub hold_reason: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// For serial-tracked items: the serials of this part (else taken in order)
    #[serde(default)]
    pub serials: Option<Vec<String>>,
}

/// A disposition of a returned lot (`POST /returns/dispositions`). Floor work.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DispositionDto {
    pub lot_id: i64,
    pub lines: Vec<DispositionLineDto>,
    /// Answers to the return rule's checklist, one per item, when a rule applies
    #[serde(default)]
    pub checklist: Vec<CheckResult>,
    #[serde(default)]
    pub note: Option<String>,
}

/// A decision recorded.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnDisposition {
    pub id: i64,
    pub rma_receipt_id: i64,
    pub rma_id: i64,
    pub rma_number: String,
    pub lot_id: i64,
    pub lot_code: Option<String>,
    pub pallet_scan_code: Option<String>,
    pub sku: String,
    pub qty: i64,
    pub disposition: String,
    pub graded_sku: Option<String>,
    pub vendor_id: Option<i64>,
    pub vendor_name: Option<String>,
    /// The hold the units are on now (none once restocked)
    pub hold_reason: Option<String>,
    pub note: Option<String>,
    /// The outcome of a refurbish
    pub followup: bool,
    pub value: Option<f64>,
    pub adjustment_id: Option<i64>,
    /// PENDING_APPROVAL, POSTED or REJECTED
    pub adjustment_status: Option<String>,
    pub move_task_id: Option<i64>,
    pub decided_by_name: Option<String>,
    pub decided_at: DateTime<Utc>,
    pub has_photo: bool,
    #[sqlx(skip)]
    pub checklist: Vec<CheckResult>,
    #[serde(skip)]
    pub checklist_result: Option<String>,
}

const DISPOSITION_SELECT: &str = "SELECT d.id, d.rma_receipt_id, r.id AS rma_id, r.rma_number, d.lot_id, l.scan_code AS lot_code, p.scan_code AS pallet_scan_code,
        COALESCE(d.graded_sku, l.sku) AS sku, d.qty, d.disposition, d.graded_sku, d.vendor_id, v.name AS vendor_name, d.hold_reason, d.note, d.followup, d.value,
        d.adjustment_id, a.status AS adjustment_status, d.move_task_id,
        NULLIF(TRIM(COALESCE(u.first_name, '') || ' ' || COALESCE(u.last_name, '')), '') AS decided_by_name, d.decided_at,
        d.photo_data IS NOT NULL AS has_photo, d.checklist_result
    FROM return_dispositions d JOIN rma_receipts x ON x.id = d.rma_receipt_id JOIN rma_lines rl ON rl.id = x.rma_line_id JOIN rmas r ON r.id = rl.rma_id
    JOIN lots l ON l.id = d.lot_id LEFT JOIN pallets p ON p.id = l.pallet_id LEFT JOIN companies v ON v.id = d.vendor_id
    LEFT JOIN adjustments a ON a.id = d.adjustment_id LEFT JOIN users u ON u.id = d.decided_by";

fn with_checklist(mut d: ReturnDisposition) -> ReturnDisposition {
    d.checklist = d.checklist_result.as_deref().and_then(|c| serde_json::from_str(c).ok()).unwrap_or_default();
    d
}

/// Dispositions, newest first: of an RMA, of a lot, or of a warehouse.
pub async fn find_dispositions(conn: &mut SqliteConnection, warehouse_id: Option<i64>, rma_id: Option<i64>, lot_id: Option<i64>) -> FlowResult<Vec<ReturnDisposition>> {
    let rows: Vec<ReturnDisposition> = query_as(sqlx::AssertSqlSafe(format!(
        "{DISPOSITION_SELECT} WHERE (? IS NULL OR r.warehouse_id = ?) AND (? IS NULL OR r.id = ?) AND (? IS NULL OR d.lot_id = ?) ORDER BY d.id DESC LIMIT 500"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(rma_id)
    .bind(rma_id)
    .bind(lot_id)
    .bind(lot_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows.into_iter().map(with_checklist).collect())
}

pub async fn find_disposition(conn: &mut SqliteConnection, id: i64) -> FlowResult<ReturnDisposition> {
    let d: Option<ReturnDisposition> = query_as(sqlx::AssertSqlSafe(format!("{DISPOSITION_SELECT} WHERE d.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    d.map(with_checklist).ok_or_else(|| FlowError::NotFound(format!("Disposition {id}")))
}

/// What deciding did.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DispositionResult {
    pub dispositions: Vec<ReturnDisposition>,
    /// For restocked parts: where they could be put away (best first)
    pub putaway: Vec<PutawaySuggestion>,
    /// The RMA closed because every unit has its disposition
    pub rma_closed: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PutawaySuggestion {
    pub lot_id: i64,
    pub storage_id: i64,
    pub storage_name: String,
    pub scan_code: String,
}

/// After a decision commits: adjustments' follow-up and the event.
pub struct Decided {
    pub ids: Vec<i64>,
    pub adjustments: Vec<(i64, bool)>,
    pub rma_closed: bool,
}

/// A hold of the lot's own (LOT scope) with this reason.
async fn own_hold(conn: &mut SqliteConnection, lot_id: i64, reason: &str) -> FlowResult<Option<i64>> {
    Ok(query_scalar("SELECT id FROM inventory_holds WHERE scope_type = 'LOT' AND scope_id = ? AND reason = ? AND status = 'ACTIVE' AND active ORDER BY id LIMIT 1")
        .bind(lot_id)
        .bind(reason)
        .fetch_optional(&mut *conn)
        .await?)
}

/// Changes a hold's reason (the units stay held) and writes a HOLD row for the audit trail.
/// Conditional on the old reason, so two people can't decide the same units.
pub async fn swap_hold(conn: &mut SqliteConnection, hold_id: i64, from: &str, to: &str, note: &str, user_id: i64) -> FlowResult<()> {
    let done = query("UPDATE inventory_holds SET reason = ?, note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND reason = ? AND status = 'ACTIVE'")
        .bind(to)
        .bind(note)
        .bind(user_id)
        .bind(hold_id)
        .bind(from)
        .execute(&mut *conn)
        .await?;
    if done.rows_affected() != 1 {
        return Err(FlowError::Conflict("Someone else decided these units first: look again".to_string()));
    }
    let lot: i64 = query_scalar("SELECT scope_id FROM inventory_holds WHERE id = ?").bind(hold_id).fetch_one(&mut *conn).await?;
    let lots = ledger::snapshot(&mut *conn, &[lot]).await?;
    let cause = ledger::Cause::new(ledger::txn_type::HOLD, ledger::ref_type::HOLD, hold_id, user_id).reason(to).note(note.to_string());
    ledger::mark(&mut *conn, &cause, &lots).await?;
    Ok(())
}

/// The serials of a returned part: those named (which must be in the lot), else the first ones
/// by serial. Moves them to `to_lot` when it differs.
async fn take_serials(conn: &mut SqliteConnection, from_lot: i64, to_lot: i64, qty: i64, named: Option<&[String]>, user_id: i64) -> FlowResult<Vec<i64>> {
    let all: Vec<(i64, String)> = query_as("SELECT id, serial FROM serials WHERE lot_id = ? AND status = 'RETURNED' ORDER BY serial").bind(from_lot).fetch_all(&mut *conn).await?;
    if all.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<i64> = match named.filter(|n| !n.is_empty()) {
        Some(names) => {
            let mut ids = Vec::new();
            for n in names {
                let found = all.iter().find(|(_, s)| s == n.trim()).ok_or_else(|| FlowError::Invalid(format!("Serial {} isn't in lot {from_lot}", n.trim())))?;
                ids.push(found.0);
            }
            if ids.len() as i64 != qty {
                return Err(FlowError::Invalid(format!("Name {qty} serials for this part ({} named)", ids.len())));
            }
            ids
        }
        None => all.iter().take(qty as usize).map(|s| s.0).collect(),
    };
    if to_lot != from_lot {
        for id in &ids {
            query("UPDATE serials SET lot_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(to_lot).bind(user_id).bind(id).execute(&mut *conn).await?;
            crate::serials::service::record_event(&mut *conn, *id, "MOVED", Some(to_lot), ("LOT", from_lot), user_id).await?;
        }
    }
    Ok(ids)
}

#[derive(FromRow)]
struct LotNow {
    warehouse_id: i64,
    sku: String,
    status: String,
    item_qty: i64,
    pallet_id: Option<i64>,
    storage_id: Option<i64>,
    rma_receipt_id: Option<i64>,
}

/// Records dispositions of a returned lot inside the caller's transaction.
pub async fn decide_in(app: &AppState, conn: &mut SqliteConnection, dto: &DispositionDto, from_action: bool, user: &AuthenticatedUser) -> FlowResult<Decided> {
    let user_id = user.user_id;
    let lot: LotNow = query_as("SELECT COALESCE(warehouse_id, 0) AS warehouse_id, sku, status, item_qty, pallet_id, storage_id, rma_receipt_id FROM lots WHERE id = ? AND active")
        .bind(dto.lot_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Lot {}", dto.lot_id)))?;
    let hold = own_hold(&mut *conn, dto.lot_id, RETURN_PENDING).await?.ok_or_else(|| FlowError::Invalid(format!("Lot {} isn't a return waiting for a disposition", dto.lot_id)))?;
    let receipt = lot.rma_receipt_id.ok_or_else(|| FlowError::Invalid(format!("Lot {} didn't come back on an RMA", dto.lot_id)))?;
    if !["RECEIVED", "STORED"].contains(&lot.status.as_str()) {
        return Err(FlowError::Conflict(format!("Lot {} is {}", dto.lot_id, lot.status)));
    }
    let (rma_id, rma_number, rma_type): (i64, String, String) = query_as(
        "SELECT r.id, r.rma_number, r.rma_type FROM rma_receipts x JOIN rma_lines l ON l.id = x.rma_line_id JOIN rmas r ON r.id = l.rma_id WHERE x.id = ?",
    )
    .bind(receipt)
    .fetch_one(&mut *conn)
    .await?;
    if dto.lines.is_empty() {
        return Err(FlowError::Invalid("Decide at least one part".to_string()));
    }
    let total: i64 = dto.lines.iter().map(|l| l.qty).sum();
    if dto.lines.iter().any(|l| l.qty <= 0) || total > lot.item_qty {
        return Err(FlowError::Invalid(format!("Lot {} has {} undecided: each part is above 0 and they add up to no more", dto.lot_id, lot.item_qty)));
    }
    let recalled: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM lot_holds_v WHERE lot_id = ? AND reason = 'RECALL')").bind(dto.lot_id).fetch_one(&mut *conn).await?;
    // The return rule's checklist (§16.4's editor, context RETURN).
    let rule = crate::quality::service::rule_for(&mut *conn, lot.warehouse_id, &lot.sku, RETURN_CONTEXT).await?;
    let checklist = match &rule {
        Some(rule) if !from_action => {
            let mut answered: Vec<&str> = dto.checklist.iter().map(|r| r.item.trim()).collect();
            answered.sort();
            let mut expected: Vec<&str> = rule.checklist.iter().map(String::as_str).collect();
            expected.sort();
            if answered != expected {
                return Err(FlowError::Invalid(format!("Answer each checklist item once: {}", rule.checklist.join("; "))));
            }
            Some(serde_json::to_string(&dto.checklist).unwrap_or_default())
        }
        _ => (!dto.checklist.is_empty()).then(|| serde_json::to_string(&dto.checklist).unwrap_or_default()),
    };
    let common_note = clean(dto.note.as_deref(), 512, "The note")?;

    let mut remaining = lot.item_qty;
    let mut ids = Vec::new();
    let mut adjustments = Vec::new();
    for (i, line) in dto.lines.iter().enumerate() {
        let n = i + 1;
        let disposition = line.disposition.trim().to_uppercase();
        if !DISPOSITIONS.contains(&disposition.as_str()) {
            return Err(FlowError::Invalid(format!("Part {n}: a disposition is one of {}", DISPOSITIONS.join(", "))));
        }
        if disposition == RESTOCK && (rma_type == super::rma::kind::RECALL || recalled) {
            return Err(FlowError::Invalid(format!("Part {n}: recalled stock is never restocked: quarantine it, send it back to the vendor or dispose of it")));
        }
        let note = clean(line.note.as_deref(), 512, "The note")?.or(common_note.clone());
        // The part decided: the lot itself when it takes the rest, else split off.
        let target = if line.qty == remaining {
            dto.lot_id
        } else {
            let before = ledger::snapshot(&mut *conn, &[dto.lot_id]).await?;
            let pallet = lot.pallet_id.ok_or_else(|| FlowError::Invalid(format!("Lot {} isn't on a pallet", dto.lot_id)))?;
            let new_id = crate::moves::service::split_lot(&mut *conn, dto.lot_id, line.qty, &lot.status, pallet, lot.storage_id, user_id).await?;
            let after = ledger::snapshot(&mut *conn, &[dto.lot_id, new_id]).await?;
            let cause = ledger::Cause::new(ledger::txn_type::MOVE, ledger::ref_type::RMA, rma_id, user_id)
                .note(format!("{rma_number}: split from lot {} into lot {new_id} for {}", dto.lot_id, disposition.to_lowercase()));
            ledger::record(&mut *conn, &cause, &before, &after).await?;
            new_id
        };
        remaining -= line.qty;
        take_serials(&mut *conn, dto.lot_id, target, line.qty, line.serials.as_deref(), user_id).await?;
        let target_hold = if target == dto.lot_id { hold } else { own_hold(&mut *conn, target, RETURN_PENDING).await?.ok_or_else(|| FlowError::Invalid("The split part lost its hold".into()))? };
        let (cost, _) = crate::costing::lot_cost(&mut *conn, target).await?;
        let value = cost.map(|c| ((c * line.qty as f64) * 100.0).round() / 100.0);
        let (hold_reason, graded, vendor, adjustment, task) = apply(app, &mut *conn, target, target_hold, &lot, line, &disposition, &rma_number, user_id).await?;
        if let Some(a) = adjustment {
            adjustments.push(a);
        }
        let id = sqlx::query_scalar::<_, i64>(
            "INSERT INTO return_dispositions (rma_receipt_id, lot_id, qty, disposition, graded_sku, vendor_id, hold_reason, checklist_result, note, value,
                adjustment_id, move_task_id, decided_by)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(receipt)
        .bind(target)
        .bind(line.qty)
        .bind(&disposition)
        .bind(&graded)
        .bind(vendor)
        .bind(&hold_reason)
        .bind(&checklist)
        .bind(&note)
        .bind(value)
        .bind(adjustment.map(|a| a.0))
        .bind(task)
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?
        ;
        ids.push(id);
    }
    // Nothing left waiting on the lot: its overdue exception closes.
    if own_hold(&mut *conn, dto.lot_id, RETURN_PENDING).await?.is_none() {
        close_exception(&mut *conn, ExceptionCode::ReturnNotDispositioned, dto.lot_id, "Dispositioned", user_id).await?;
    }
    let rma_closed = super::rma::auto_close(app, &mut *conn, rma_id, user_id).await?;
    Ok(Decided { ids, adjustments, rma_closed })
}

/// What one disposition does to its part. Returns the hold reason after it, the graded SKU, the
/// vendor, the adjustment (id, waits for approval) and the move task.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
async fn apply(
    app: &AppState,
    conn: &mut SqliteConnection,
    lot_id: i64,
    hold: i64,
    lot: &LotNow,
    line: &DispositionLineDto,
    disposition: &str,
    rma_number: &str,
    user_id: i64,
) -> FlowResult<(Option<String>, Option<String>, Option<i64>, Option<(i64, bool)>, Option<i64>)> {
    match disposition {
        RESTOCK => {
            let graded = line.graded_sku.as_deref().map(str::trim).filter(|g| !g.is_empty()).map(str::to_string);
            if let Some(g) = &graded {
                regrade(&mut *conn, lot_id, &lot.sku, g, rma_number, user_id).await?;
            }
            crate::quality::service::release_in(&mut *conn, hold, Some(&format!("Restocked ({rma_number})")), user_id).await?;
            let serials: Vec<i64> = query_scalar("SELECT id FROM serials WHERE lot_id = ? AND status = 'RETURNED'").bind(lot_id).fetch_all(&mut *conn).await?;
            for s in serials {
                query("UPDATE serials SET status = 'IN_STOCK', sku = (SELECT sku FROM lots WHERE id = ?), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                    .bind(lot_id)
                    .bind(user_id)
                    .bind(s)
                    .execute(&mut *conn)
                    .await?;
                crate::serials::service::record_event(&mut *conn, s, "RESTOCKED", Some(lot_id), (ledger::ref_type::RMA, 0), user_id).await?;
            }
            Ok((None, graded, None, None, None))
        }
        QUARANTINE => {
            let reason = line.hold_reason.as_deref().map(|r| r.trim().to_uppercase()).unwrap_or_else(|| DAMAGE.to_string());
            if reason != DAMAGE && reason != "INVESTIGATION" {
                return Err(FlowError::Invalid("A quarantined return is held for DAMAGE or INVESTIGATION".to_string()));
            }
            swap_hold(&mut *conn, hold, RETURN_PENDING, &reason, &format!("Quarantined return ({rma_number})"), user_id).await?;
            Ok((Some(reason), None, None, None, None))
        }
        REFURBISH => {
            swap_hold(&mut *conn, hold, RETURN_PENDING, REFURBISH_HOLD, &format!("Refurbishing a return ({rma_number})"), user_id).await?;
            let to: Option<i64> = query_scalar("SELECT id FROM storage_space WHERE warehouse_id = ? AND active AND space_type = ? ORDER BY id LIMIT 1")
                .bind(lot.warehouse_id)
                .bind(REFURBISH_SPACE)
                .fetch_optional(&mut *conn)
                .await?;
            let task = match to {
                Some(to) => {
                    let dto = crate::moves::service::MoveTaskDto {
                        lot_id: Some(lot_id),
                        pallet_id: None,
                        to_storage_id: Some(to),
                        qty: None,
                        priority: None,
                        note: Some(format!("Take {rma_number}'s return to refurbish")),
                    };
                    let id = crate::moves::service::create_task(&mut *conn, "MOVE", &dto, (Some(ledger::ref_type::RMA), None), user_id).await?;
                    Some(id)
                }
                None => None,
            };
            Ok((Some(REFURBISH_HOLD.to_string()), None, None, None, task))
        }
        RETURN_TO_VENDOR => {
            let vendor = vendor_for(&mut *conn, &lot.sku, line.vendor_id).await?;
            swap_hold(&mut *conn, hold, RETURN_PENDING, RTV_PENDING, &format!("To go back to the vendor ({rma_number})"), user_id).await?;
            Ok((Some(RTV_PENDING.to_string()), None, Some(vendor), None, None))
        }
        DISPOSE => {
            swap_hold(&mut *conn, hold, RETURN_PENDING, DAMAGE, &format!("Being scrapped ({rma_number})"), user_id).await?;
            let qty: i64 = query_scalar("SELECT item_qty FROM lots WHERE id = ?").bind(lot_id).fetch_one(&mut *conn).await?;
            let dto = crate::adjustments::service::AdjustmentDto {
                lot_id,
                qty_delta: -qty,
                reason_code: RETURN_SCRAP.to_string(),
                note: Some(format!("Return scrapped ({rma_number})")),
            };
            let a = crate::adjustments::service::request_in(app, &mut *conn, &dto, Some((ledger::ref_type::RMA, 0)), user_id).await?;
            Ok((Some(DAMAGE.to_string()), None, None, Some(a), None))
        }
        _ => Err(FlowError::Invalid(format!("Unknown disposition {disposition}"))),
    }
}

/// The vendor a return goes back to: the one chosen (a company that is a vendor), else the
/// item's preferred vendor.
pub async fn vendor_for(conn: &mut SqliteConnection, sku: &str, chosen: Option<i64>) -> FlowResult<i64> {
    let vendor = match chosen {
        Some(v) => Some(v),
        None => query_scalar::<_, Option<i64>>("SELECT prefered_vendor_id FROM items WHERE sku = ?").bind(sku).fetch_optional(&mut *conn).await?.flatten(),
    };
    let vendor = vendor.ok_or_else(|| FlowError::Invalid(format!("{sku} has no preferred vendor: choose who it goes back to")))?;
    let is_vendor: Option<bool> = query_scalar("SELECT is_vendor FROM companies WHERE id = ? AND active").bind(vendor).fetch_optional(&mut *conn).await?;
    match is_vendor {
        Some(true) => Ok(vendor),
        Some(false) => Err(FlowError::Invalid(format!("Company {vendor} isn't a vendor"))),
        None => Err(FlowError::NotFound(format!("Company {vendor}"))),
    }
}

/// Re-SKUs a lot to a graded item (decision D3) with a pair of RETURN_REGRADE ledger rows, one
/// out of the original SKU and one into the graded one, at the same cost.
async fn regrade(conn: &mut SqliteConnection, lot_id: i64, sku: &str, graded: &str, rma_number: &str, user_id: i64) -> FlowResult<()> {
    let from: Option<Option<String>> = query_scalar("SELECT graded_from_sku FROM items WHERE sku = ? AND active").bind(graded).fetch_optional(&mut *conn).await?;
    match from {
        None => return Err(FlowError::NotFound(format!("Item {graded}"))),
        Some(f) if f.as_deref() != Some(sku) => return Err(FlowError::Invalid(format!("{graded} isn't a graded version of {sku}"))),
        Some(_) => {}
    }
    crate::costing::fix_cost(&mut *conn, &[lot_id]).await?;
    let before = ledger::snapshot(&mut *conn, &[lot_id]).await?;
    query("UPDATE lots SET sku = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(graded).bind(user_id).bind(lot_id).execute(&mut *conn).await?;
    let after = ledger::snapshot(&mut *conn, &[lot_id]).await?;
    let cause = ledger::Cause::new(ledger::txn_type::RETURN_REGRADE, ledger::ref_type::RMA, 0, user_id).note(format!("{rma_number}: restocked as {graded}"));
    ledger::regrade(&mut *conn, &cause, &before[0], &after[0]).await?;
    Ok(())
}

/// After a decision commits: approval exceptions or adjustment events, and `return.dispositioned`.
pub async fn after_decided(app: &AppState, decided: &Decided, user_id: i64) -> FlowResult<DispositionResult> {
    for (id, pending) in &decided.adjustments {
        crate::adjustments::service::after_request(app, *id, *pending, user_id).await?;
    }
    let mut conn = app.pool.acquire().await?;
    let mut dispositions = Vec::new();
    for id in &decided.ids {
        dispositions.push(find_disposition(&mut conn, *id).await?);
    }
    drop(conn);
    let mut putaway = Vec::new();
    for d in dispositions.iter().filter(|d| d.disposition == RESTOCK) {
        if let Ok(locations) = crate::receiving::service::locations_for_lot(d.lot_id, &app.pool).await
            && let Some(loc) = locations.into_iter().next()
        {
            putaway.push(PutawaySuggestion { lot_id: d.lot_id, storage_id: loc.id, storage_name: loc.name, scan_code: loc.scan_code });
        }
    }
    emit_dispositioned(app, &dispositions).await;
    Ok(DispositionResult { dispositions, putaway, rma_closed: decided.rma_closed })
}

async fn emit_dispositioned(app: &AppState, dispositions: &[ReturnDisposition]) {
    let Some(first) = dispositions.first() else { return };
    let Ok(mut conn) = app.pool.acquire().await else { return };
    let rma = super::rma::find_rma(&mut conn, first.rma_id).await.ok();
    drop(conn);
    integrations::emit(
        app,
        event::RETURN_DISPOSITIONED,
        serde_json::json!({
            "schemaVersion": SCHEMA_VERSION, "rmaId": first.rma_id, "rmaNumber": first.rma_number,
            "warehouseId": rma.as_ref().map(|r| r.warehouse_id), "customerId": rma.as_ref().and_then(|r| r.customer_id),
            "orderId": rma.as_ref().and_then(|r| r.order_id), "rmaStatus": rma.as_ref().map(|r| r.status.clone()),
            "dispositions": dispositions.iter().map(|d| serde_json::json!({
                "dispositionId": d.id, "receiptId": d.rma_receipt_id, "lotId": d.lot_id, "lotCode": d.lot_code, "sku": d.sku, "qty": d.qty,
                "disposition": d.disposition, "gradedSku": d.graded_sku, "vendorId": d.vendor_id, "value": d.value, "followup": d.followup,
                "adjustmentId": d.adjustment_id, "adjustmentStatus": d.adjustment_status, "decidedAt": d.decided_at,
            })).collect::<Vec<_>>(),
        }),
    );
}

/// Records dispositions (floor work; the route checks).
pub async fn decide(app: &AppState, dto: &DispositionDto, user: &AuthenticatedUser) -> FlowResult<DispositionResult> {
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let decided = decide_in(app, &mut trans, dto, false, user).await?;
    trans.commit().await?;
    after_decided(app, &decided, user.user_id).await
}

/// Finishing a refurbish (`PUT /returns/refurbish/{lotId}/complete`).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RefurbishDoneDto {
    /// RESTOCK, DISPOSE or RETURN_TO_VENDOR
    pub outcome: String,
    #[serde(default)]
    pub vendor_id: Option<i64>,
    #[serde(default)]
    pub note: Option<String>,
}

/// Finishes the refurbish of a lot on a REFURBISH hold: restocked, disposed of, or sent back to
/// the vendor. Recorded as a follow-up disposition.
pub async fn refurbish_done(app: &AppState, lot_id: i64, dto: &RefurbishDoneDto, user: &AuthenticatedUser) -> FlowResult<DispositionResult> {
    let outcome = dto.outcome.trim().to_uppercase();
    if ![RESTOCK, DISPOSE, RETURN_TO_VENDOR].contains(&outcome.as_str()) {
        return Err(FlowError::Invalid("A refurbish ends in RESTOCK, DISPOSE or RETURN_TO_VENDOR".to_string()));
    }
    let mut trans = crate::db::begin_write(&app.pool).await?;
    let lot: LotNow = query_as("SELECT COALESCE(warehouse_id, 0) AS warehouse_id, sku, status, item_qty, pallet_id, storage_id, rma_receipt_id FROM lots WHERE id = ? AND active")
        .bind(lot_id)
        .fetch_optional(&mut *trans)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Lot {lot_id}")))?;
    let hold = own_hold(&mut trans, lot_id, REFURBISH_HOLD).await?.ok_or_else(|| FlowError::Invalid(format!("Lot {lot_id} isn't being refurbished")))?;
    let receipt = lot.rma_receipt_id.ok_or_else(|| FlowError::Invalid(format!("Lot {lot_id} didn't come back on an RMA")))?;
    let (rma_id, rma_number): (i64, String) =
        query_as("SELECT r.id, r.rma_number FROM rma_receipts x JOIN rma_lines l ON l.id = x.rma_line_id JOIN rmas r ON r.id = l.rma_id WHERE x.id = ?")
            .bind(receipt)
            .fetch_one(&mut *trans)
            .await?;
    let line = DispositionLineDto { qty: lot.item_qty, disposition: outcome.clone(), vendor_id: dto.vendor_id, note: dto.note.clone(), ..Default::default() };
    // The hold is REFURBISH now: treat it as the pending one for the outcome.
    swap_hold(&mut trans, hold, REFURBISH_HOLD, RETURN_PENDING, &format!("Refurbished ({rma_number})"), user.user_id).await?;
    let (hold_reason, _, vendor, adjustment, _) = apply(app, &mut trans, lot_id, hold, &lot, &line, &outcome, &rma_number, user.user_id).await?;
    let (cost, _) = crate::costing::lot_cost(&mut trans, lot_id).await?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO return_dispositions (rma_receipt_id, lot_id, qty, disposition, vendor_id, hold_reason, note, followup, value, adjustment_id, decided_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, true, ?, ?, ?) RETURNING id",
    )
    .bind(receipt)
    .bind(lot_id)
    .bind(lot.item_qty)
    .bind(&outcome)
    .bind(vendor)
    .bind(&hold_reason)
    .bind(clean(dto.note.as_deref(), 512, "The note")?.unwrap_or_else(|| "After refurbish".to_string()))
    .bind(cost.map(|c| ((c * lot.item_qty as f64) * 100.0).round() / 100.0))
    .bind(adjustment.map(|a| a.0))
    .bind(user.user_id)
    .fetch_one(&mut *trans)
    .await?
    ;
    let rma_closed = super::rma::auto_close(app, &mut trans, rma_id, user.user_id).await?;
    trans.commit().await?;
    let decided = Decided { ids: vec![id], adjustments: adjustment.into_iter().collect(), rma_closed };
    after_decided(app, &decided, user.user_id).await
}

/// A RETURN_SCRAP adjustment posted: the lot's returned serials are SCRAPPED and, once nothing is
/// left, the lot's own holds close (called from the adjustment's post).
pub async fn on_scrapped(conn: &mut SqliteConnection, lot_id: i64, adjustment_id: i64, qty_after: i64, user_id: i64) -> FlowResult<()> {
    let serials: Vec<i64> = query_scalar("SELECT id FROM serials WHERE lot_id = ? AND status = 'RETURNED' ORDER BY serial").bind(lot_id).fetch_all(&mut *conn).await?;
    for s in serials {
        query("UPDATE serials SET status = 'SCRAPPED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(s).execute(&mut *conn).await?;
        crate::serials::service::record_event(&mut *conn, s, "SCRAPPED", Some(lot_id), (ledger::ref_type::ADJUSTMENT, adjustment_id), user_id).await?;
    }
    if qty_after == 0 {
        let holds: Vec<i64> = query_scalar("SELECT id FROM inventory_holds WHERE scope_type = 'LOT' AND scope_id = ? AND status = 'ACTIVE' AND active")
            .bind(lot_id)
            .fetch_all(&mut *conn)
            .await?;
        for h in holds {
            query(
                "UPDATE inventory_holds SET status = 'RELEASED', released_by = ?, released_at = CURRENT_TIMESTAMP, release_note = ?, updated_by = ?,
                    updated_at = CURRENT_TIMESTAMP WHERE id = ?",
            )
            .bind(user_id)
            .bind(format!("Scrapped (adjustment {adjustment_id})"))
            .bind(user_id)
            .bind(h)
            .execute(&mut *conn)
            .await?;
        }
        for code in [ExceptionCode::ReturnNotDispositioned, ExceptionCode::RtvPendingStale] {
            close_exception(&mut *conn, code, lot_id, "Scrapped", user_id).await?;
        }
    }
    Ok(())
}

/// Resolves an open exception of this code about `ref_id`.
pub async fn close_exception(conn: &mut SqliteConnection, code: ExceptionCode, ref_id: i64, note: &str, user_id: i64) -> FlowResult<()> {
    query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE code = ? AND ref_id = ? AND status = 'NEW' AND active")
        .bind(note)
        .bind(user_id)
        .bind(code as i32)
        .bind(ref_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

// ------------------------------------------------------------------------------ report

/// A row of the returns report (`GET /reports/returns`).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnsReportRow {
    /// The reason code, disposition, customer, or SKU
    pub key: String,
    pub label: Option<String>,
    pub units: i64,
    /// At the cost the units came back at
    pub value: f64,
    /// For `groupBy=sku`: units shipped in the same period, and returned ÷ shipped
    #[sqlx(default)]
    pub shipped: Option<i64>,
    #[sqlx(default)]
    pub return_rate: Option<f64>,
}

/// Units and value returned in `[from, to]` (days), by reason, disposition, customer or SKU.
pub async fn report(conn: &mut SqliteConnection, warehouse_id: i64, from: &str, to: &str, group_by: &str) -> FlowResult<Vec<ReturnsReportRow>> {
    let (key, label, join) = match group_by {
        "reason" => ("rl.return_reason", "rr.description", "LEFT JOIN return_reasons rr ON rr.code = rl.return_reason"),
        "customer" => ("COALESCE(CAST(r.customer_id AS TEXT), '')", "COALESCE(c.name, o.ship_to_name)", "LEFT JOIN companies c ON c.id = r.customer_id LEFT JOIN orders o ON o.id = r.order_id"),
        "sku" => ("rl.sku", "i.name", "LEFT JOIN items i ON i.sku = rl.sku"),
        "disposition" => {
            return Ok(query_as(
                "SELECT d.disposition AS key, NULL AS label, CAST(SUM(d.qty) AS INTEGER) AS units, ROUND(COALESCE(SUM(d.value), 0), 2) AS value
                 FROM return_dispositions d JOIN rma_receipts x ON x.id = d.rma_receipt_id JOIN rma_lines rl ON rl.id = x.rma_line_id JOIN rmas r ON r.id = rl.rma_id
                 WHERE (? = 0 OR r.warehouse_id = ?) AND NOT d.followup AND date(d.decided_at) BETWEEN date(?) AND date(?)
                 GROUP BY d.disposition ORDER BY units DESC, key",
            )
            .bind(warehouse_id)
            .bind(warehouse_id)
            .bind(from)
            .bind(to)
            .fetch_all(&mut *conn)
            .await?)
        }
        other => return Err(FlowError::Invalid(format!("groupBy is reason, disposition, customer or sku, not {other}"))),
    };
    let mut rows: Vec<ReturnsReportRow> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {key} AS key, {label} AS label, CAST(SUM(x.qty) AS INTEGER) AS units,
            ROUND(COALESCE(SUM((SELECT t.extended_cost FROM inventory_transactions t WHERE t.lot_id = x.lot_id AND t.txn_type = 'RETURN' ORDER BY t.id LIMIT 1)), 0), 2) AS value
         FROM rma_receipts x JOIN rma_lines rl ON rl.id = x.rma_line_id JOIN rmas r ON r.id = rl.rma_id {join}
         WHERE (? = 0 OR r.warehouse_id = ?) AND date(x.received_at) BETWEEN date(?) AND date(?)
         GROUP BY {key} ORDER BY units DESC, key"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(from)
    .bind(to)
    .fetch_all(&mut *conn)
    .await?;
    if group_by == "sku" {
        for row in rows.iter_mut() {
            let shipped: i64 = query_scalar(
                "SELECT COALESCE(-SUM(qty_delta), 0) FROM inventory_transactions WHERE txn_type = 'SHIP' AND sku = ? AND (? = 0 OR warehouse_id = ?)
                   AND date(created_at) BETWEEN date(?) AND date(?)",
            )
            .bind(&row.key)
            .bind(warehouse_id)
            .bind(warehouse_id)
            .bind(from)
            .bind(to)
            .fetch_one(&mut *conn)
            .await?;
            row.shipped = Some(shipped);
            row.return_rate = (shipped > 0).then(|| ((row.units as f64 / shipped as f64) * 10000.0).round() / 10000.0);
        }
    }
    Ok(rows)
}

pub fn report_csv(rows: &[ReturnsReportRow], group_by: &str) -> String {
    let mut out = format!("{group_by},name,units,value,shipped,return_rate\n");
    for r in rows {
        out.push_str(&format!(
            "{},{},{},{:.2},{},{}\n",
            crate::reports::csv_field(&r.key),
            crate::reports::csv_field(r.label.as_deref().unwrap_or_default()),
            r.units,
            r.value,
            r.shipped.map(|s| s.to_string()).unwrap_or_default(),
            r.return_rate.map(|s| format!("{s:.4}")).unwrap_or_default()
        ));
    }
    out
}
