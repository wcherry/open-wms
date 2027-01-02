//! Resolve actions (agent_docs/design.md §14.2): what can be done about an exception, by its
//! code, and doing it. Most actions change the warehouse (reschedule a load, move a lot) and
//! then resolve the exception; action 0 only records a note.
//!
//! An action is identified by `(actionId, refId)`; `refId` says which dock, location or lot it
//! applies to. Only the actions offered for an exception can be taken.

use sqlx::{query, query_as, query_scalar, SqlitePool};

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::cycle_counts::{accept_count, schedule_recount};
use crate::inventory::ledger;
use crate::loads::lot_status;
use crate::loads::status::LoadStatus;
use crate::receiving::{locations_for_lot, move_lot, put_away_pallet, putaway_candidates};

use super::domain::{Exception, ExceptionCode, ResolveAction};

pub mod action {
    pub const MANUAL: i32 = 0;
    pub const DISPOSE_LOT: i32 = 10;
    pub const DELAY_HOUR: i32 = 20;
    pub const DELAY_DAY: i32 = 21;
    pub const CANCEL_LOAD: i32 = 22;
    pub const ASSIGN_DOCK: i32 = 30;
    pub const PUT_AWAY: i32 = 40;
    pub const MOVE_LOT: i32 = 60;
    pub const HOLD_LOT: i32 = 61;
    pub const MARK_ABSENT: i32 = 70;
    pub const START_WORK: i32 = 90;
    pub const ACCEPT_COUNT: i32 = 120;
    pub const RECOUNT: i32 = 121;
    pub const DELAY_ORDER_DAY: i32 = 130;
    pub const PRIORITIZE_ORDER: i32 = 131;
    pub const RECOUNT_LOCATION: i32 = 140;
    pub const REALLOCATE: i32 = 141;
    pub const CUT_LINE: i32 = 142;
    pub const RUSH_WAVE: i32 = 150;
    pub const APPROVE_ADJUSTMENT: i32 = 180;
    pub const REJECT_ADJUSTMENT: i32 = 181;
    pub const REALLOCATE_HELD: i32 = 190;
    pub const RELEASE_HOLDS: i32 = 191;
    pub const FREE_SLOT: i32 = 260;
    pub const ASK_TO_REBOOK: i32 = 261;
    pub const RESEND_RECEIPT: i32 = 270;
    pub const ACKNOWLEDGE_RECEIPT: i32 = 271;
    pub const RELEASE_DAMAGE: i32 = 280;
    /// Exception 28: send the damaged lot back to its vendor on a vendor return (§18.3)
    pub const RETURN_DAMAGED: i32 = 281;
    pub const SCRAP_DAMAGED: i32 = 282;
    pub const MOVE_TO_DOCK: i32 = 290;
    pub const TASK_TO_QUEUE: i32 = 310;
    pub const REASSIGN_TASK: i32 = 311;
    pub const ASSIGN_NEXT_TASK: i32 = 320;
    pub const RECORD_INDIRECT: i32 = 321;
    /// Exception 22: the RMA made at the dock is right (design.md §18.1)
    pub const CONFIRM_DOCK_RMA: i32 = 220;
    /// Exception 23: restock the returned lot as it is, without the checklist (§18.2)
    pub const RESTOCK_AS_IS: i32 = 230;
    /// Exception 24: start a vendor return for the lot (§18.3)
    pub const START_VENDOR_RETURN: i32 = 240;
}

/// A short pick task's location, lot, load and load line, if the load is still open.
#[derive(sqlx::FromRow)]
struct ShortTask {
    warehouse_id: i64,
    storage_id: Option<i64>,
    storage_name: Option<String>,
    lot_id: i64,
    load_id: i64,
    load_line_id: i64,
    load_open: bool,
}

async fn short_task(task_id: i64, pool: &SqlitePool) -> Result<Option<ShortTask>, sqlx::Error> {
    query_as("SELECT t.warehouse_id, t.from_storage_id AS storage_id, ss.name AS storage_name, p.lot_id, t.load_id, p.load_line_id,
            ld.status NOT IN ('COMPLETED', 'CANCELLED') AS load_open
        FROM work_tasks t JOIN picks p ON p.id = t.pick_id JOIN loads ld ON ld.id = t.load_id
        LEFT JOIN storage_space ss ON ss.id = t.from_storage_id WHERE t.id = ?")
        .bind(task_id)
        .fetch_optional(pool)
        .await
}

pub async fn find_exception(id: i64, pool: &SqlitePool) -> FlowResult<Exception> {
    let ex: Option<Exception> = query_as("SELECT * FROM exceptions WHERE id = ? AND active").bind(id).fetch_optional(pool).await?;
    ex.ok_or_else(|| FlowError::NotFound(format!("Exception {id}")))
}

#[derive(sqlx::FromRow)]
struct OpenLoad {
    load_type: String,
    status: String,
    warehouse_id: i64,
    dock_id: Option<i64>,
}

async fn open_load(load_id: i64, pool: &SqlitePool) -> Result<Option<OpenLoad>, sqlx::Error> {
    query_as("SELECT load_type, status, warehouse_id, dock_id FROM loads
        WHERE id = ? AND active AND status NOT IN ('COMPLETED', 'CANCELLED')")
        .bind(load_id)
        .fetch_optional(pool)
        .await
}

/// The actions offered for an exception, the manual one always last.
pub async fn compute_resolve_actions(ex: &Exception, app_state: &AppState) -> FlowResult<Vec<ResolveAction>> {
    let pool = &app_state.pool;
    let ref_id = ex.ref_id.unwrap_or_default();
    let mut actions = Vec::new();
    if ex.status == "NEW" {
        match ExceptionCode::from_i32(ex.code) {
            Some(ExceptionCode::LotExpiry) => {
                let in_stock: bool = query_scalar(sqlx::AssertSqlSafe(format!(
                    "SELECT EXISTS(SELECT 1 FROM lots WHERE id = ? AND active AND {})",
                    lot_status::IN_STOCK_SQL
                )))
                .bind(ref_id)
                .fetch_one(pool)
                .await?;
                if in_stock {
                    actions.push(ResolveAction::new(action::DISPOSE_LOT, ref_id, format!("Dispose of lot {ref_id} (remove it from stock)")));
                }
            }
            Some(ExceptionCode::LoadOverdue) | Some(ExceptionCode::EmptyLoad) => {
                if open_load(ref_id, pool).await?.is_some() {
                    if ex.code == ExceptionCode::LoadOverdue as i32 {
                        actions.push(ResolveAction::new(action::DELAY_HOUR, ref_id, format!("Reschedule load {ref_id} one hour later")));
                        actions.push(ResolveAction::new(action::DELAY_DAY, ref_id, format!("Reschedule load {ref_id} one day later")));
                    }
                    actions.push(ResolveAction::new(action::CANCEL_LOAD, ref_id, format!("Cancel load {ref_id}")));
                }
            }
            Some(ExceptionCode::NoDockAvailable) => {
                if let Some(load) = open_load(ref_id, pool).await? {
                    let docks: Vec<(i64, String, i64)> = query_as("SELECT d.id, d.name,
                            (SELECT COUNT(*) FROM loads l WHERE l.dock_id = d.id AND l.active AND l.status NOT IN ('COMPLETED', 'CANCELLED'))
                        FROM docks d WHERE d.warehouse_id = ? AND d.active AND d.id IS NOT ? ORDER BY d.id")
                        .bind(load.warehouse_id)
                        .bind(load.dock_id)
                        .fetch_all(pool)
                        .await?;
                    for (dock_id, name, open) in docks {
                        actions.push(ResolveAction::new(action::ASSIGN_DOCK, dock_id, format!("Use dock {name} ({open} open loads)")));
                    }
                }
            }
            Some(ExceptionCode::NoStorageAvailable) | Some(ExceptionCode::NotPutAway) => {
                if let Ok((fits, _)) = putaway_candidates(ref_id, app_state).await {
                    for loc in fits.into_iter().take(3) {
                        actions.push(ResolveAction::new(
                            action::PUT_AWAY,
                            loc.id,
                            format!("Put pallet {ref_id} away in {} ({} of {} used)", loc.name, loc.occupied, loc.capacity),
                        ));
                    }
                }
            }
            Some(ExceptionCode::TemperatureMismatch) => {
                if let Ok(fits) = locations_for_lot(ref_id, pool).await {
                    for loc in fits.into_iter().take(3) {
                        let temp = loc.temperature.map(|t| format!(", {t}°")).unwrap_or_default();
                        actions.push(ResolveAction::new(action::MOVE_LOT, loc.id, format!("Move lot {ref_id} to {}{temp}", loc.name)));
                    }
                }
                let held: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM lot_holds_v WHERE lot_id = ? AND reason = 'TEMPERATURE')")
                    .bind(ref_id)
                    .fetch_one(pool)
                    .await?;
                if !held {
                    actions.push(ResolveAction::new(action::HOLD_LOT, ref_id, format!("Place lot {ref_id} on hold (TEMPERATURE) until it is checked")));
                }
            }
            Some(ExceptionCode::MissedClockIn) => {
                let assigned: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM shift_workers WHERE id = ? AND active)")
                    .bind(ref_id)
                    .fetch_one(pool)
                    .await?;
                if assigned {
                    actions.push(ResolveAction::new(action::MARK_ABSENT, ref_id, "Mark the worker absent (take them off the shift)"));
                }
            }
            Some(ExceptionCode::DockIdle) => {
                if let Some(load) = open_load(ref_id, pool).await? {
                    if load.status == LoadStatus::AtDock.as_str() {
                        let next = if load.load_type == "SHIPPING" { "loading" } else { "unloading" };
                        actions.push(ResolveAction::new(action::START_WORK, ref_id, format!("Start {next} load {ref_id}")));
                    }
                }
            }
            Some(ExceptionCode::CycleCountVariance) => {
                actions.push(ResolveAction::new(action::ACCEPT_COUNT, ref_id, "Accept the counted quantities (correct the stock)"));
                actions.push(ResolveAction::new(action::RECOUNT, ref_id, "Schedule a recount of the location"));
            }
            Some(ExceptionCode::OrderLate) => {
                let open: Option<(String, i64)> = query_as("SELECT order_number, priority FROM orders WHERE id = ? AND active AND status NOT IN ('SHIPPED', 'CANCELLED')")
                    .bind(ref_id)
                    .fetch_optional(pool)
                    .await?;
                if let Some((number, priority)) = open {
                    actions.push(ResolveAction::new(action::DELAY_ORDER_DAY, ref_id, format!("Move order {number}'s ship date to tomorrow")));
                    if priority > 1 {
                        actions.push(ResolveAction::new(action::PRIORITIZE_ORDER, ref_id, format!("Make order {number} top priority (1)")));
                    }
                }
            }
            Some(ExceptionCode::ShortPick) => {
                if let Some(t) = short_task(ref_id, pool).await? {
                    if let (Some(_), Some(name)) = (t.storage_id, &t.storage_name) {
                        actions.push(ResolveAction::new(action::RECOUNT_LOCATION, ref_id, format!("Count {name} today")));
                    }
                    if t.load_open {
                        actions.push(ResolveAction::new(action::REALLOCATE, ref_id, format!("Allocate load {} again (from other lots)", t.load_id)));
                        actions.push(ResolveAction::new(action::CUT_LINE, ref_id, format!("Ship load {} without the missing quantity", t.load_id)));
                    }
                }
            }
            Some(ExceptionCode::WaveAtRisk) => {
                let open: Option<(String, i64)> = query_as(
                    "SELECT w.name, (SELECT COUNT(*) FROM work_tasks t WHERE t.wave_id = w.id AND t.active AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND t.priority > 1)
                     FROM waves w WHERE w.id = ? AND w.status IN ('RELEASED', 'PICKING')",
                )
                .bind(ref_id)
                .fetch_optional(pool)
                .await?;
                if let Some((name, not_urgent)) = open.filter(|(_, n)| *n > 0) {
                    actions.push(ResolveAction::new(action::RUSH_WAVE, ref_id, format!("Make wave {name}'s {not_urgent} remaining tasks top priority (1)")));
                }
            }
            Some(ExceptionCode::AdjustmentApproval) => {
                let pending: Option<(String, i64, String)> =
                    query_as("SELECT sku, qty_delta, reason_code FROM adjustments WHERE id = ? AND status = 'PENDING_APPROVAL' AND active")
                        .bind(ref_id)
                        .fetch_optional(pool)
                        .await?;
                if let Some((sku, delta, reason)) = pending {
                    actions.push(ResolveAction::new(action::APPROVE_ADJUSTMENT, ref_id, format!("Approve: change {sku} by {delta} ({reason})")));
                    actions.push(ResolveAction::new(action::REJECT_ADJUSTMENT, ref_id, "Reject: leave the stock as it is"));
                }
            }
            Some(ExceptionCode::PickOnHeldStock) => {
                let pick: Option<(i64, i64)> = query_as("SELECT load_id, lot_id FROM picks WHERE id = ? AND status = 'PENDING' AND active")
                    .bind(ref_id)
                    .fetch_optional(pool)
                    .await?;
                if let Some((load_id, lot_id)) = pick {
                    actions.push(ResolveAction::new(action::REALLOCATE_HELD, ref_id, format!("Cancel the pick and allocate load {load_id} again from stock not on hold")));
                    actions.push(ResolveAction::new(action::RELEASE_HOLDS, lot_id, format!("Release the holds on lot {lot_id} and keep the pick")));
                }
            }
            Some(ExceptionCode::TaskStalled) => {
                let task: Option<(i64, Option<i64>)> =
                    query_as("SELECT warehouse_id, assigned_to FROM work_tasks WHERE id = ? AND active AND status = 'IN_PROGRESS'")
                        .bind(ref_id)
                        .fetch_optional(pool)
                        .await?;
                if let Some((warehouse_id, holder)) = task {
                    actions.push(ResolveAction::new(action::TASK_TO_QUEUE, ref_id, format!("Return task {ref_id} to the queue for someone else")));
                    let mut conn = pool.acquire().await?;
                    let free = crate::tasks::floor::find_workers(&mut conn, Some(warehouse_id)).await?;
                    for w in free.iter().filter(|w| w.clocked_in && w.current_task_id.is_none() && Some(w.id) != holder).take(5) {
                        actions.push(ResolveAction::new(action::REASSIGN_TASK, w.id, format!("Give task {ref_id} to {} (free now)", w.name)));
                    }
                }
            }
            Some(ExceptionCode::AppointmentNoShow) => {
                let booked: Option<Option<i64>> = query_scalar("SELECT carrier_company_id FROM dock_appointments WHERE id = ? AND status = 'BOOKED'")
                    .bind(ref_id)
                    .fetch_optional(pool)
                    .await?;
                if let Some(carrier) = booked {
                    actions.push(ResolveAction::new(action::FREE_SLOT, ref_id, format!("Free the slot: mark appointment {ref_id} a no-show (its loads keep their dock)")));
                    if let Some(c) = carrier {
                        let mut conn = pool.acquire().await?;
                        let users = crate::appointments::service::carrier_emails(&mut conn, c).await?;
                        if !users.is_empty() {
                            actions.push(ResolveAction::new(action::ASK_TO_REBOOK, ref_id, format!("Free the slot and email the carrier's {} users to book again", users.len())));
                        }
                    }
                }
            }
            Some(ExceptionCode::ReceiptDiscrepancy) => {
                let report: Option<String> = query_scalar("SELECT status FROM receipt_reports WHERE load_id = ?").bind(ref_id).fetch_optional(pool).await?;
                if report.is_some_and(|s| s != crate::receipts::service::status::ACKNOWLEDGED) {
                    let mut conn = pool.acquire().await?;
                    if let Ok(to) = crate::receipts::service::email_target_for_load(&mut conn, app_state, ref_id).await? {
                        actions.push(ResolveAction::new(action::RESEND_RECEIPT, ref_id, format!("Email the receipt report to the vendor ({to}) again")));
                    }
                    actions.push(ResolveAction::new(action::ACKNOWLEDGE_RECEIPT, ref_id, format!("Mark the receipt report of load {ref_id} acknowledged by the vendor")));
                }
            }
            Some(ExceptionCode::DamagedOnReceipt) => {
                let held: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM lot_holds_v WHERE lot_id = ? AND reason = 'DAMAGE')").bind(ref_id).fetch_one(pool).await?;
                if held {
                    actions.push(ResolveAction::new(action::RELEASE_DAMAGE, ref_id, format!("Release the DAMAGE hold on lot {ref_id}: the damage is cosmetic, sell it")));
                }
                let lot: Option<(i64, String)> = query_as("SELECT item_qty, sku FROM lots WHERE id = ? AND active AND status IN ('RECEIVED', 'STORED') AND item_qty > 0")
                    .bind(ref_id)
                    .fetch_optional(pool)
                    .await?;
                if held {
                    let mut conn = pool.acquire().await?;
                    let wh: Option<i64> = query_scalar("SELECT warehouse_id FROM lots WHERE id = ?").bind(ref_id).fetch_optional(&mut *conn).await?.flatten();
                    if let Some(wh) = wh
                        && let Some(c) = crate::returns::vendor::candidates(&mut conn, wh, None).await?.into_iter().find(|c| c.lot_id == ref_id)
                        && let Some(vendor) = c.vendor_id
                    {
                        let name = c.vendor_name.unwrap_or_else(|| format!("vendor {vendor}"));
                        actions.push(ResolveAction::new(action::RETURN_DAMAGED, vendor, format!("Send lot {ref_id} back to {name} on a vendor return")));
                    }
                }
                if let Some((qty, sku)) = lot {
                    actions.push(ResolveAction::new(action::SCRAP_DAMAGED, ref_id, format!("Scrap the {qty} {sku} with a QUALITY_REJECT adjustment (it may wait for approval)")));
                }
            }
            Some(ExceptionCode::TrailerDetention) => {
                let mut conn = pool.acquire().await?;
                if let Some((dock_id, name)) = crate::yard::service::free_dock_for(&mut conn, ref_id).await? {
                    actions.push(ResolveAction::new(action::MOVE_TO_DOCK, dock_id, format!("Make a priority-1 yard move of the trailer to dock {name}")));
                }
            }
            Some(ExceptionCode::WorkerIdle) => {
                let name: Option<String> = query_scalar(
                    "SELECT u.first_name || ' ' || u.last_name FROM users u
                     WHERE u.id = ? AND u.active AND EXISTS (SELECT 1 FROM timeclock c WHERE c.user_id = u.id AND c.clock_out IS NULL)",
                )
                .bind(ref_id)
                .fetch_optional(pool)
                .await?;
                if let Some(name) = name {
                    actions.push(ResolveAction::new(action::ASSIGN_NEXT_TASK, ref_id, format!("Give {name} the next task from the queue")));
                    for (i, a) in crate::labor::service::ACTIVITIES.iter().enumerate() {
                        actions.push(ResolveAction::new(action::RECORD_INDIRECT, i as i64, format!("Record {name}'s idle time as {}", a.to_lowercase())));
                    }
                }
            }
            Some(ExceptionCode::UnauthorizedReturn) => {
                let mut conn = pool.acquire().await?;
                if let Ok(a) = crate::returns::rma::find_arrival(&mut conn, ref_id).await
                    && let Some(number) = a.rma_number
                {
                    actions.push(ResolveAction::new(action::CONFIRM_DOCK_RMA, ref_id, format!("Confirm {number}, made at the dock")));
                }
            }
            Some(ExceptionCode::ReturnNotDispositioned) => {
                let mut conn = pool.acquire().await?;
                let f = crate::returns::disposition::PendingFilter { lot_id: Some(ref_id), ..Default::default() };
                if let Some(p) = crate::returns::disposition::pending(app_state, &mut conn, &f).await?.into_iter().next()
                    && p.can_restock
                {
                    actions.push(ResolveAction::new(action::RESTOCK_AS_IS, ref_id, format!("Restock lot {ref_id} as it is ({} {})", p.qty, p.sku)));
                }
            }
            Some(ExceptionCode::RtvPendingStale) => {
                let mut conn = pool.acquire().await?;
                let wh: Option<i64> = query_scalar("SELECT warehouse_id FROM lots WHERE id = ?").bind(ref_id).fetch_optional(&mut *conn).await?.flatten();
                if let Some(wh) = wh
                    && let Some(c) = crate::returns::vendor::candidates(&mut conn, wh, None).await?.into_iter().find(|c| c.lot_id == ref_id)
                    && let Some(vendor) = c.vendor_id
                {
                    let name = c.vendor_name.unwrap_or_else(|| format!("vendor {vendor}"));
                    actions.push(ResolveAction::new(action::START_VENDOR_RETURN, vendor, format!("Start a vendor return of lot {ref_id} to {name}")));
                }
            }
            Some(ExceptionCode::LowStock) | Some(ExceptionCode::DockOverCapacity) | Some(ExceptionCode::LedgerMismatch) | Some(ExceptionCode::CrossDockStale)
            | Some(ExceptionCode::QcOverdue) | Some(ExceptionCode::TransferOverdue) | Some(ExceptionCode::RegionNearlyFull)
            | Some(ExceptionCode::RecallStockMoved) | Some(ExceptionCode::RecallActivated) | Some(ExceptionCode::KpiBelowTarget) | None => {}
        }
    }
    actions.push(ResolveAction::new(action::MANUAL, 0, "Resolved manually, no further action required"));
    Ok(actions)
}

/// Takes the action and returns what was done, for the resolve note.
async fn apply(ex: &Exception, chosen: &ResolveAction, user: &AuthenticatedUser, app_state: &AppState) -> FlowResult<String> {
    let pool = &app_state.pool;
    let ref_id = ex.ref_id.unwrap_or_default();
    let done = match chosen.action_id {
        action::MANUAL => "Resolved manually".to_string(),
        action::DISPOSE_LOT => {
            let mut trans = crate::db::begin_write(&pool).await?;
            let before = ledger::snapshot(&mut trans, &[ref_id]).await?;
            query("UPDATE lots SET status = ?, storage_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(lot_status::EXPIRED)
                .bind(user.user_id)
                .bind(ref_id)
                .execute(&mut *trans)
                .await?;
            let after = ledger::snapshot(&mut trans, &[ref_id]).await?;
            let cause = ledger::Cause::new(ledger::txn_type::DISPOSE, ledger::ref_type::EXCEPTION, ex.id.unwrap_or_default(), user.user_id)
                .reason(crate::adjustments::service::EXPIRED)
                .note("Expired");
            ledger::record(&mut trans, &cause, &before, &after).await?;
            if let Some(lot) = before.first().filter(|l| l.on_hand() > 0) {
                crate::adjustments::service::record_posted(
                    &mut trans,
                    ref_id,
                    lot.storage_id,
                    lot.item_qty,
                    -lot.item_qty,
                    crate::adjustments::service::EXPIRED,
                    ledger::ref_type::EXCEPTION,
                    ex.id.unwrap_or_default(),
                    user.user_id,
                )
                .await?;
            }
            trans.commit().await?;
            crate::adjustments::service::emit_recorded(app_state, ledger::ref_type::EXCEPTION, ex.id.unwrap_or_default()).await;
            format!("Disposed of lot {ref_id}")
        }
        action::DELAY_HOUR | action::DELAY_DAY => {
            let minutes = if chosen.action_id == action::DELAY_HOUR { 60 } else { 24 * 60 };
            query("UPDATE loads SET expected_delivery = datetime(expected_delivery, '+' || ? || ' minutes'),
                    updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(minutes)
                .bind(user.user_id)
                .bind(ref_id)
                .execute(pool)
                .await?;
            format!("Rescheduled load {ref_id} by {}", if minutes == 60 { "one hour" } else { "one day" })
        }
        action::CANCEL_LOAD => {
            crate::loads::change_load_status(ref_id, LoadStatus::Cancelled.as_str(), user, app_state).await?;
            format!("Cancelled load {ref_id}")
        }
        action::ASSIGN_DOCK => {
            query("UPDATE loads SET dock_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(chosen.ref_id)
                .bind(user.user_id)
                .bind(ref_id)
                .execute(pool)
                .await?;
            format!("Assigned load {ref_id} to dock {}", chosen.ref_id)
        }
        action::PUT_AWAY => {
            let scan_code: String = query_scalar("SELECT scan_code FROM storage_space WHERE id = ?")
                .bind(chosen.ref_id)
                .fetch_one(pool)
                .await?;
            let result = put_away_pallet(ref_id, &scan_code, user, pool).await?;
            format!("Put pallet {ref_id} away in {}", result.storage.name)
        }
        action::MOVE_LOT => {
            let location = move_lot(ref_id, chosen.ref_id, ex.id.unwrap_or_default(), user, pool).await?;
            format!("Moved lot {ref_id} to {}", location.name)
        }
        action::MARK_ABSENT => {
            query("UPDATE shift_workers SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(user.user_id)
                .bind(ref_id)
                .execute(pool)
                .await?;
            format!("Took the worker off shift assignment {ref_id}")
        }
        action::START_WORK => {
            let load = open_load(ref_id, pool).await?.ok_or_else(|| FlowError::Invalid(format!("Load {ref_id} is finished")))?;
            let next = if load.load_type == "SHIPPING" { LoadStatus::Loading } else { LoadStatus::Unloading };
            crate::loads::change_load_status(ref_id, next.as_str(), user, app_state).await?;
            format!("Load {ref_id} is now {next}")
        }
        action::ACCEPT_COUNT => {
            let corrected = accept_count(ref_id, user, pool).await?;
            crate::adjustments::service::emit_recorded(app_state, ledger::ref_type::CYCLE_COUNT, ref_id).await;
            format!("Corrected {corrected} lots from cycle count {ref_id}")
        }
        action::DELAY_ORDER_DAY => {
            query("UPDATE orders SET requested_ship_date = datetime('now', '+1 day'), updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(user.user_id)
                .bind(ref_id)
                .execute(pool)
                .await?;
            format!("Moved order {ref_id}'s ship date to tomorrow")
        }
        action::HOLD_LOT => {
            if !crate::auth::rbac::has(user, crate::auth::rbac::Permission::ManageQuality) {
                return Err(FlowError::Invalid(format!("Your role ({}) may not place holds", user.role)));
            }
            let dto = crate::quality::HoldDto {
                scope_type: crate::quality::service::scope::LOT.to_string(),
                scope_id: Some(ref_id),
                reason: crate::quality::service::TEMPERATURE.to_string(),
                note: Some(format!("Stored outside its temperature range (exception {})", ex.id.unwrap_or_default())),
                ..Default::default()
            };
            let hold = crate::quality::service::place(app_state, &dto, user.user_id).await?;
            format!("Placed hold {} on lot {ref_id}", hold.id)
        }
        action::REALLOCATE_HELD => {
            let pick: (i64, i64) = query_as("SELECT load_id, lot_id FROM picks WHERE id = ? AND status = 'PENDING' AND active")
                .bind(ref_id)
                .fetch_optional(pool)
                .await?
                .ok_or_else(|| FlowError::Invalid(format!("Pick {ref_id} isn't pending any more")))?;
            let (load_id, lot_id) = pick;
            let mut trans = crate::db::begin_write(&pool).await?;
            query("UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'PENDING'")
                .bind(user.user_id)
                .bind(ref_id)
                .execute(&mut *trans)
                .await?;
            let allocation = crate::picking::allocate_in(&mut trans, load_id, false, &[lot_id], None, user).await?;
            let changes = crate::orders::service::refresh_load_orders(&mut trans, load_id, user.user_id).await?;
            trans.commit().await?;
            crate::orders::service::emit_changes(app_state, &changes);
            let missing: i64 = allocation.shortages.iter().map(|s| s.qty).sum();
            format!("Cancelled pick {ref_id} and allocated load {load_id} again: {} new picks, {missing} still short", allocation.picks.len())
        }
        action::RELEASE_HOLDS => {
            if !crate::auth::rbac::has(user, crate::auth::rbac::Permission::ManageQuality) {
                return Err(FlowError::Invalid(format!("Your role ({}) may not release holds", user.role)));
            }
            let holds: Vec<i64> = query_scalar("SELECT DISTINCT hold_id FROM lot_holds_v WHERE lot_id = ? ORDER BY hold_id")
                .bind(chosen.ref_id)
                .fetch_all(pool)
                .await?;
            let note = format!("Released to keep pick {ref_id} (exception {})", ex.id.unwrap_or_default());
            for id in &holds {
                crate::quality::service::release(app_state, *id, Some(&note), user.user_id).await?;
            }
            format!("Released {} holds on lot {}", holds.len(), chosen.ref_id)
        }
        action::TASK_TO_QUEUE | action::REASSIGN_TASK => {
            let to = (chosen.action_id == action::REASSIGN_TASK).then_some(chosen.ref_id);
            let mut trans = crate::db::begin_write(&pool).await?;
            let task = crate::tasks::floor::assign(&mut trans, ref_id, to, user.user_id).await?;
            trans.commit().await?;
            match task.assigned_to_name {
                Some(name) => format!("Gave task {ref_id} to {name}"),
                None => format!("Returned task {ref_id} to the queue"),
            }
        }
        action::FREE_SLOT | action::ASK_TO_REBOOK => {
            use crate::appointments::service as appt;
            let mut conn = pool.acquire().await?;
            let a = appt::find(&mut conn, app_state, ref_id).await?;
            if a.status != appt::status::BOOKED {
                return Err(FlowError::Invalid(format!("Appointment {ref_id} is {} now", a.status.to_lowercase())));
            }
            let mut emailed = 0;
            if chosen.action_id == action::ASK_TO_REBOOK {
                if app_state.config.smtp_url.is_none() {
                    return Err(FlowError::Invalid("Email isn't set up (SMTP_URL), so the carrier can't be emailed".to_string()));
                }
                let to = match a.carrier_company_id {
                    Some(c) => appt::carrier_emails(&mut conn, c).await?,
                    None => vec![],
                };
                let text = format!("{}\nThe truck didn't arrive, so the slot has been freed. Please book a new time in the carrier portal.\n", appt::describe(&a));
                for address in &to {
                    crate::notifications::send_email(app_state, address, &format!("Missed dock appointment {ref_id}: please book again"), text.clone())
                        .await
                        .map_err(FlowError::Upstream)?;
                    emailed += 1;
                }
            }
            appt::set_status(&mut conn, ref_id, appt::status::NO_SHOW, user.user_id).await?;
            let a = appt::find(&mut conn, app_state, ref_id).await?;
            crate::integrations::emit(app_state, crate::integrations::event::APPOINTMENT_CHANGED, appt::event_data(&a));
            if emailed > 0 {
                format!("Marked appointment {ref_id} a no-show and emailed {emailed} carrier users to book again")
            } else {
                format!("Marked appointment {ref_id} a no-show; its slot is free")
            }
        }
        action::RESEND_RECEIPT => {
            let to = crate::receipts::service::send_now(app_state, ref_id, user.user_id).await?;
            format!("Emailed the receipt report of load {ref_id} to {to}")
        }
        action::ACKNOWLEDGE_RECEIPT => {
            crate::receipts::service::set_status(app_state, ref_id, crate::receipts::service::status::ACKNOWLEDGED, None, user.user_id).await?;
            format!("Marked the receipt report of load {ref_id} acknowledged")
        }
        action::CONFIRM_DOCK_RMA => format!("Confirmed the RMA made at the dock for arrival {ref_id}"),
        action::RESTOCK_AS_IS => {
            crate::auth::rbac::require(user, crate::auth::rbac::Permission::ManageReturns).map_err(|_| FlowError::Invalid(format!("Your role ({}) may not restock returns", user.role)))?;
            let qty: i64 = query_scalar("SELECT item_qty FROM lots WHERE id = ?").bind(ref_id).fetch_one(pool).await?;
            let dto = crate::returns::disposition::DispositionDto {
                lot_id: ref_id,
                lines: vec![crate::returns::disposition::DispositionLineDto { qty, disposition: crate::returns::disposition::RESTOCK.to_string(), ..Default::default() }],
                note: Some(format!("Restocked as it is (exception {})", ex.id.unwrap_or_default())),
                ..Default::default()
            };
            let mut trans = crate::db::begin_write(pool).await?;
            let decided = crate::returns::disposition::decide_in(app_state, &mut trans, &dto, true, user).await?;
            trans.commit().await?;
            crate::returns::disposition::after_decided(app_state, &decided, user.user_id).await?;
            format!("Restocked lot {ref_id}")
        }
        action::START_VENDOR_RETURN | action::RETURN_DAMAGED => {
            crate::auth::rbac::require(user, crate::auth::rbac::Permission::ManageReturns).map_err(|_| FlowError::Invalid(format!("Your role ({}) may not start vendor returns", user.role)))?;
            let mut trans = crate::db::begin_write(pool).await?;
            let wh: i64 = query_scalar("SELECT COALESCE(warehouse_id, 0) FROM lots WHERE id = ?").bind(ref_id).fetch_one(&mut *trans).await?;
            let dto = crate::returns::vendor::VendorReturnDto {
                warehouse_id: wh,
                vendor_id: chosen.ref_id,
                note: Some(format!("From exception {}", ex.id.unwrap_or_default())),
                lines: vec![crate::returns::vendor::VendorReturnLineDto { lot_id: ref_id, ..Default::default() }],
                ..Default::default()
            };
            let id = crate::returns::vendor::create(&mut trans, &dto, user.user_id).await?;
            let number: String = query_scalar("SELECT rtv_number FROM vendor_returns WHERE id = ?").bind(id).fetch_one(&mut *trans).await?;
            trans.commit().await?;
            format!("Started vendor return {number} for lot {ref_id}")
        }
        action::RELEASE_DAMAGE | action::SCRAP_DAMAGED => {
            if !crate::auth::rbac::has(user, crate::auth::rbac::Permission::ManageQuality) {
                return Err(FlowError::Invalid(format!("Your role ({}) may not release or scrap held stock", user.role)));
            }
            let holds: Vec<i64> = query_scalar("SELECT DISTINCT hold_id FROM lot_holds_v WHERE lot_id = ? AND reason = 'DAMAGE' ORDER BY hold_id")
                .bind(ref_id)
                .fetch_all(pool)
                .await?;
            if chosen.action_id == action::RELEASE_DAMAGE {
                let note = format!("Damage is cosmetic (exception {})", ex.id.unwrap_or_default());
                for id in &holds {
                    crate::quality::service::release(app_state, *id, Some(&note), user.user_id).await?;
                }
                format!("Released the DAMAGE hold on lot {ref_id}")
            } else {
                let qty: i64 = query_scalar("SELECT item_qty FROM lots WHERE id = ?").bind(ref_id).fetch_one(pool).await?;
                let adjustment = crate::adjustments::service::request(
                    app_state,
                    &crate::adjustments::service::AdjustmentDto {
                        lot_id: ref_id,
                        qty_delta: -qty,
                        reason_code: crate::quality::service::QUALITY_REJECT.to_string(),
                        note: Some(format!("Arrived damaged (exception {})", ex.id.unwrap_or_default())),
                        serials: None,
                    },
                    user.user_id,
                )
                .await?;
                if adjustment.status == "POSTED" {
                    for id in &holds {
                        crate::quality::service::release(app_state, *id, Some("Scrapped"), user.user_id).await?;
                    }
                    format!("Scrapped {qty} of lot {ref_id} (adjustment {})", adjustment.id)
                } else {
                    format!("Asked to scrap {qty} of lot {ref_id}: adjustment {} waits for approval, and the lot stays on hold", adjustment.id)
                }
            }
        }
        action::MOVE_TO_DOCK => {
            let dto = crate::yard::service::YardMoveDto { trailer_id: ref_id, to_spot_id: None, to_dock_id: Some(chosen.ref_id), priority: Some(1),
                note: Some(format!("Detention (exception {})", ex.id.unwrap_or_default())) };
            let mut trans = crate::db::begin_write(pool).await?;
            let task = crate::yard::service::create_move(&mut trans, &dto, user.user_id).await?;
            let title = crate::tasks::floor::find_task(&mut trans, task).await?.title;
            trans.commit().await?;
            format!("{title} (yard move task {task}, priority 1)")
        }
        action::ASSIGN_NEXT_TASK => {
            let (name, role): (String, String) = query_as("SELECT first_name || ' ' || last_name, role FROM users WHERE id = ?").bind(ref_id).fetch_one(pool).await?;
            let worker = AuthenticatedUser { user_id: ref_id, role, api_key_id: None };
            let skip = app_state.get_setting_as_i64_or_default(ex.warehouse_id, "task_skip_minutes", 10);
            let mut trans = crate::db::begin_write(pool).await?;
            crate::tasks::floor::sync_floor_tasks(&mut trans, Some(ex.warehouse_id), user.user_id).await?;
            let id = crate::tasks::floor::next_task(&mut trans, &worker, ex.warehouse_id, None, None, skip)
                .await?
                .ok_or_else(|| FlowError::Invalid(format!("There is nothing in the queue {name} may do")))?;
            let task = crate::tasks::floor::find_task(&mut trans, id).await?;
            trans.commit().await?;
            format!("Gave {name} task {id}: {}", task.title)
        }
        action::RECORD_INDIRECT => {
            let activity = crate::labor::service::ACTIVITIES.get(chosen.ref_id as usize).copied().unwrap_or("OTHER");
            let mut trans = crate::db::begin_write(pool).await?;
            let idle = crate::labor::service::idle_workers(&mut trans).await?.into_iter().find(|w| w.user_id == ref_id);
            let idle = idle.ok_or_else(|| FlowError::Invalid(format!("User {ref_id} isn't idle any more")))?;
            let note = format!("Recorded from exception {}", ex.id.unwrap_or_default());
            crate::labor::service::record_activity(&mut trans, ref_id, ex.warehouse_id, activity, idle.since, &note, user.user_id).await?;
            trans.commit().await?;
            format!("Recorded {} minutes of {}'s time as {}", idle.minutes, idle.name, activity.to_lowercase())
        }
        action::APPROVE_ADJUSTMENT | action::REJECT_ADJUSTMENT => {
            if !crate::auth::rbac::has(user, crate::auth::rbac::Permission::ApproveAdjustments) {
                return Err(FlowError::Invalid(format!("Your role ({}) may not approve stock adjustments", user.role)));
            }
            let approve = chosen.action_id == action::APPROVE_ADJUSTMENT;
            let a = crate::adjustments::service::decide(app_state, ref_id, approve, &Default::default(), user.user_id).await?;
            format!("{} adjustment {} of {} by {}", if approve { "Approved" } else { "Rejected" }, a.id, a.sku, a.qty_delta)
        }
        action::RUSH_WAVE => {
            let done = query("UPDATE work_tasks SET priority = 1, updated_by = ?, updated_at = CURRENT_TIMESTAMP
                    WHERE wave_id = ? AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')")
                .bind(user.user_id)
                .bind(ref_id)
                .execute(pool)
                .await?;
            format!("Made {} tasks of wave {ref_id} top priority", done.rows_affected())
        }
        action::PRIORITIZE_ORDER => {
            query("UPDATE orders SET priority = 1, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(user.user_id)
                .bind(ref_id)
                .execute(pool)
                .await?;
            format!("Made order {ref_id} top priority")
        }
        action::RECOUNT_LOCATION | action::REALLOCATE | action::CUT_LINE => {
            let t = short_task(ref_id, pool).await?.ok_or_else(|| FlowError::NotFound(format!("Pick task {ref_id}")))?;
            match chosen.action_id {
                action::RECOUNT_LOCATION => {
                    let storage_id = t.storage_id.ok_or_else(|| FlowError::Invalid("The task has no location".to_string()))?;
                    let dto = crate::cycle_counts::ScheduleCountsDto { warehouse_id: t.warehouse_id, storage_ids: vec![storage_id], scheduled_for: None };
                    crate::cycle_counts::schedule_counts(&dto, user, pool).await?;
                    format!("Scheduled a count of {} today", t.storage_name.unwrap_or_default())
                }
                action::REALLOCATE => {
                    let mut trans = crate::db::begin_write(&pool).await?;
                    let allocation = crate::picking::allocate_in(&mut trans, t.load_id, false, &[t.lot_id], None, user).await?;
                    let changes = crate::orders::service::refresh_load_orders(&mut trans, t.load_id, user.user_id).await?;
                    trans.commit().await?;
                    crate::orders::service::emit_changes(app_state, &changes);
                    let missing: i64 = allocation.shortages.iter().map(|s| s.qty).sum();
                    format!("Allocated load {} again: {} new picks, {missing} still short", t.load_id, allocation.picks.len())
                }
                _ => {
                    let mut trans = crate::db::begin_write(&pool).await?;
                    let allocated: i64 = query_scalar("SELECT COALESCE(SUM(qty), 0) FROM picks WHERE load_line_id = ? AND status IN ('PENDING', 'PICKED') AND active")
                        .bind(t.load_line_id)
                        .fetch_one(&mut *trans)
                        .await?;
                    query("UPDATE load_lines SET qty = CASE WHEN ? > 0 THEN ? ELSE qty END, active = ? > 0, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                        .bind(allocated)
                        .bind(allocated)
                        .bind(allocated)
                        .bind(user.user_id)
                        .bind(t.load_line_id)
                        .execute(&mut *trans)
                        .await?;
                    let changes = crate::orders::service::refresh_load_orders(&mut trans, t.load_id, user.user_id).await?;
                    trans.commit().await?;
                    crate::orders::service::emit_changes(app_state, &changes);
                    format!("Load {} now ships {allocated} on that line", t.load_id)
                }
            }
        }
        action::RECOUNT => {
            let new_id = schedule_recount(ref_id, user, pool).await?;
            format!("Scheduled recount {new_id}")
        }
        other => return Err(FlowError::Invalid(format!("Unknown action {other}"))),
    };
    Ok(done)
}

/// Takes one of the offered actions and resolves the exception. Returns what was done.
pub async fn resolve_with_action(
    id: i64,
    action_id: i32,
    action_ref_id: i64,
    note: Option<String>,
    user: &AuthenticatedUser,
    app_state: &AppState,
) -> FlowResult<String> {
    let ex = find_exception(id, &app_state.pool).await?;
    if ex.status != "NEW" {
        return Err(FlowError::Conflict(format!("Exception {id} is already {}", ex.status)));
    }
    let offered = compute_resolve_actions(&ex, app_state).await?;
    let chosen = offered
        .into_iter()
        .find(|a| a.action_id == action_id && (a.action_id == action::MANUAL || a.ref_id == action_ref_id))
        .ok_or_else(|| FlowError::Invalid(format!("Action {action_id} (ref {action_ref_id}) isn't available for exception {id}")))?;

    let done = apply(&ex, &chosen, user, app_state).await?;
    let note = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    let text = match &note {
        Some(n) => format!("{done}. {n}"),
        None => done.clone(),
    };
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    query("UPDATE exceptions SET status = 'RESOLVED', resolve_action_id = ?, resolve_ref_id = ?, resolve_note = ?,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(chosen.action_id)
        .bind(chosen.ref_id)
        .bind(&text)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *trans)
        .await?;
    query("INSERT INTO exception_resolve_actions (exception_id, action_id, text, ref_id, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(id)
        .bind(chosen.action_id)
        .bind(&text)
        .bind(chosen.ref_id)
        .bind(user.user_id)
        .bind(user.user_id)
        .execute(&mut *trans)
        .await?;
    trans.commit().await?;
    Ok(done)
}
