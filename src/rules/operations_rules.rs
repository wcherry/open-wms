//! The Phase 2 rules (agent_docs/design.md §14.1): low stock, temperature mismatch, missed
//! clock-ins, dock capacity and idle docks, pallets not put away, empty loads, and scheduling
//! due cycle counts. Thresholds come from settings, per warehouse.

use log::info;
use sqlx::{query_as, query_scalar};

use crate::common::{AppState, DbError};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};

/// Raises each exception unless an open one already exists; returns how many were added.
async fn raise(app_state: &AppState, exceptions: Vec<ExceptionDto>) -> Result<usize, DbError> {
    let mut added = 0;
    for ex in exceptions {
        if add_unique_exception(ex, app_state).await? {
            added += 1;
        }
    }
    Ok(added)
}

/// An item whose usable stock (received or stored) in a warehouse is below its safety stock.
/// Checked in the item's preferred warehouse and wherever it has stock. Out of stock is an
/// error; low is a warning.
async fn low_stock(app_state: &AppState) -> Result<usize, DbError> {
    let rows: Vec<(i64, i64, String, String, i64, i64, Option<i64>)> = query_as(
        "SELECT w.id, i.id, i.sku, i.name, i.safety_stock_qty,
            COALESCE((SELECT SUM(l.item_qty) FROM lots l
                WHERE l.sku = i.sku AND l.warehouse_id = w.id AND l.active AND l.status IN ('RECEIVED', 'STORED')), 0) AS available,
            i.saftey_stock_reorder_qty
        FROM items i
        JOIN warehouses w ON w.active AND (w.id = i.prefered_warehouse_id
            OR EXISTS (SELECT 1 FROM lots l WHERE l.sku = i.sku AND l.warehouse_id = w.id AND l.active))
        WHERE i.active AND COALESCE(i.safety_stock_qty, 0) > 0",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let exceptions = rows
        .into_iter()
        .filter(|r| r.5 < r.4)
        .map(|(warehouse_id, item_id, sku, name, safety, available, reorder)| {
            let level = if available == 0 { ExceptionLevel::Error } else { ExceptionLevel::Warning };
            let reorder = reorder.filter(|q| *q > 0).map(|q| format!("; reorder {q}")).unwrap_or_default();
            ExceptionDto::new(
                format!("{name} ({sku}) is low: {available} on hand, safety stock {safety}{reorder}"),
                warehouse_id,
                level,
                ExceptionCode::LowStock,
                item_id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// A stored lot whose location's temperature is outside its item's range (or unknown).
async fn temperature_mismatch(app_state: &AppState) -> Result<usize, DbError> {
    let rows: Vec<(Option<i64>, i64, String, String, Option<f64>, Option<f64>, Option<f64>)> = query_as(
        "SELECT l.warehouse_id, l.id, l.sku, ss.name, CAST(ss.temperture AS FLOAT),
            CAST(i.temperture_min AS FLOAT), CAST(i.temperture_max AS FLOAT)
        FROM lots l
        JOIN storage_space ss ON ss.id = l.storage_id
        JOIN items i ON i.sku = l.sku
        WHERE l.active AND l.status = 'STORED' AND (i.temperture_min IS NOT NULL OR i.temperture_max IS NOT NULL)
          AND (ss.temperture IS NULL
            OR (i.temperture_min IS NOT NULL AND CAST(ss.temperture AS FLOAT) < CAST(i.temperture_min AS FLOAT))
            OR (i.temperture_max IS NOT NULL AND CAST(ss.temperture AS FLOAT) > CAST(i.temperture_max AS FLOAT)))",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let exceptions = rows
        .into_iter()
        .map(|(warehouse_id, lot_id, sku, location, temp, min, max)| {
            let range = format!("{}..{}", min.map(|t| t.to_string()).unwrap_or_default(), max.map(|t| t.to_string()).unwrap_or_default());
            let at = temp.map(|t| format!("{t}°")).unwrap_or_else(|| "no set temperature".to_string());
            ExceptionDto::new(
                format!("Lot {lot_id} ({sku}) needs {range}° but {location} is at {at}"),
                warehouse_id.unwrap_or_default(),
                ExceptionLevel::Error,
                ExceptionCode::TemperatureMismatch,
                lot_id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// A worker assigned to a shift that started more than `max_late_clock_in_min` ago (within the
/// last day) with no clock-in for it.
async fn missed_clock_in(app_state: &AppState) -> Result<usize, DbError> {
    let rows: Vec<(i64, i64, String, String, i64)> = query_as(
        "SELECT s.warehouse_id, sw.id, u.first_name || ' ' || u.last_name, s.shift_id,
            CAST((julianday('now') - julianday(s.start_time)) * 1440 AS INTEGER) AS minutes_late
        FROM shift_workers sw
        JOIN shifts s ON s.id = sw.shift_id
        JOIN workers w ON w.id = sw.worker_id
        JOIN users u ON u.id = w.user_id
        WHERE sw.active AND s.active
          AND datetime(s.start_time) <= datetime('now') AND datetime(s.start_time) > datetime('now', '-1 day')
          AND NOT EXISTS (SELECT 1 FROM timeclock t WHERE t.shift_worker_id = sw.id
                OR (t.user_id = w.user_id AND datetime(t.clock_in) >= datetime(s.start_time, '-2 hours')
                    AND datetime(t.clock_in) < datetime(s.end_time)))",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let exceptions = rows
        .into_iter()
        .filter(|r| r.4 > app_state.get_setting_as_i64_or_default(r.0, "max_late_clock_in_min", 10))
        .map(|(warehouse_id, assignment, name, shift, late)| {
            ExceptionDto::new(
                format!("{name} hasn't clocked in for shift {shift} ({late} minutes late)"),
                warehouse_id,
                ExceptionLevel::Warning,
                ExceptionCode::MissedClockIn,
                assignment,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// A dock with more than one load at it (at the dock, unloading or loading).
async fn dock_over_capacity(app_state: &AppState) -> Result<usize, DbError> {
    let rows: Vec<(i64, i64, String, i64, String)> = query_as(
        "SELECT d.warehouse_id, d.id, d.name, COUNT(*), GROUP_CONCAT(l.id, ', ')
        FROM docks d JOIN loads l ON l.dock_id = d.id
        WHERE l.active AND l.status IN ('AT_DOCK', 'UNLOADING', 'LOADING')
        GROUP BY d.id HAVING COUNT(*) > 1",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let exceptions = rows
        .into_iter()
        .map(|(warehouse_id, dock_id, name, count, loads)| {
            ExceptionDto::new(
                format!("Dock {name} has {count} loads at it at once (loads {loads})"),
                warehouse_id,
                ExceptionLevel::Error,
                ExceptionCode::DockOverCapacity,
                dock_id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// A load that arrived at its dock more than `dock_idle_min` ago and is still waiting.
async fn dock_idle(app_state: &AppState) -> Result<usize, DbError> {
    let rows: Vec<(i64, i64, Option<String>, i64)> = query_as(
        "SELECT l.warehouse_id, l.id, d.name, CAST((julianday('now') - julianday(l.actual_delivery)) * 1440 AS INTEGER)
        FROM loads l LEFT JOIN docks d ON d.id = l.dock_id
        WHERE l.active AND l.status = 'AT_DOCK' AND l.actual_delivery IS NOT NULL",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let exceptions = rows
        .into_iter()
        .filter(|r| r.3 > app_state.get_setting_as_i64_or_default(r.0, "dock_idle_min", 60))
        .map(|(warehouse_id, load_id, dock, minutes)| {
            ExceptionDto::new(
                format!("Load {load_id} has waited {minutes} minutes at dock {}", dock.unwrap_or_else(|| "?".to_string())),
                warehouse_id,
                ExceptionLevel::Warning,
                ExceptionCode::DockIdle,
                load_id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// A pallet whose lots were received more than `putaway_overdue_min` ago and aren't stored.
async fn not_put_away(app_state: &AppState) -> Result<usize, DbError> {
    let rows: Vec<(i64, i64, String, i64)> = query_as(
        "SELECT COALESCE(p.warehouse_id, MAX(l.warehouse_id)), p.id, p.scan_code,
            CAST((julianday('now') - julianday(MAX(l.updated_at))) * 1440 AS INTEGER)
        FROM pallets p JOIN lots l ON l.pallet_id = p.id
        WHERE p.active AND l.active AND l.status = 'RECEIVED'
        GROUP BY p.id",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let exceptions = rows
        .into_iter()
        .filter(|r| r.3 > app_state.get_setting_as_i64_or_default(r.0, "putaway_overdue_min", 120))
        .map(|(warehouse_id, pallet_id, code, minutes)| {
            ExceptionDto::new(
                format!("Pallet {code} was received {minutes} minutes ago and isn't put away"),
                warehouse_id,
                ExceptionLevel::Warning,
                ExceptionCode::NotPutAway,
                pallet_id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// An open load due within `empty_load_warning_hours` (or overdue) with nothing on it: no
/// pallets for a receiving load, no lines or pallets for a shipping load.
async fn empty_load(app_state: &AppState) -> Result<usize, DbError> {
    let rows: Vec<(i64, i64, String, i64)> = query_as(
        "SELECT l.warehouse_id, l.id, l.load_type, CAST((julianday(l.expected_delivery) - julianday('now')) * 24 AS INTEGER)
        FROM loads l
        WHERE l.active AND l.status IN ('SCHEDULED', 'IN_TRANSIT', 'PICKING', 'AT_DOCK')
          AND NOT EXISTS (SELECT 1 FROM pallets p WHERE p.load_id = l.id AND p.active)
          AND (l.load_type <> 'SHIPPING' OR NOT EXISTS (SELECT 1 FROM load_lines ll WHERE ll.load_id = l.id AND ll.active))",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let exceptions = rows
        .into_iter()
        .filter(|r| r.3 <= app_state.get_setting_as_i64_or_default(r.0, "empty_load_warning_hours", 24))
        .map(|(warehouse_id, load_id, load_type, _)| {
            let what = if load_type == "SHIPPING" { "no lines to ship" } else { "no pallets listed" };
            ExceptionDto::new(format!("Load {load_id} is due soon with {what}"), warehouse_id, ExceptionLevel::Warning, ExceptionCode::EmptyLoad, load_id)
        })
        .collect();
    raise(app_state, exceptions).await
}

/// A lot whose inventory ledger doesn't add up to its quantity on hand (design.md §16.1). Every
/// stock change writes the ledger in the same transaction, so this means a bug or a change made
/// outside the application.
async fn ledger_mismatch(app_state: &AppState) -> Result<usize, DbError> {
    let mut conn = app_state.pool.acquire().await?;
    let mismatches = crate::inventory::ledger::mismatches(&mut conn).await?;
    let exceptions = mismatches
        .into_iter()
        .map(|m| {
            ExceptionDto::new(
                format!("Lot {} ({}) has {} on hand but its ledger adds up to {}", m.lot_id, m.sku, m.on_hand, m.ledger),
                m.warehouse_id,
                ExceptionLevel::Error,
                ExceptionCode::LedgerMismatch,
                m.lot_id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// An order that hasn't shipped by its requested ship date (design.md §17.1).
async fn order_late(app_state: &AppState) -> Result<usize, DbError> {
    let late: Vec<(i64, i64, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT id, warehouse_id, order_number, requested_ship_date FROM orders
         WHERE active AND status NOT IN ('SHIPPED', 'CANCELLED') AND requested_ship_date IS NOT NULL
           AND datetime(requested_ship_date) < datetime('now')",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let exceptions = late
        .into_iter()
        .map(|(id, warehouse_id, number, due)| {
            ExceptionDto::new(
                format!("Order {number} was due to ship {}", due.format("%Y-%m-%d %H:%M")),
                warehouse_id,
                ExceptionLevel::Warning,
                ExceptionCode::OrderLate,
                id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// Released waves with tasks left that are within `wave_risk_margin_min` of their cutoff, or past it.
async fn wave_at_risk(app_state: &AppState) -> Result<usize, DbError> {
    let waves: Vec<(i64, i64, String, chrono::DateTime<chrono::Utc>, i64)> = sqlx::query_as(
        "SELECT w.id, w.warehouse_id, w.name, w.cutoff_at,
            (SELECT COUNT(*) FROM work_tasks t WHERE t.wave_id = w.id AND t.active AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')) AS left
         FROM waves w WHERE w.active AND w.status IN ('RELEASED', 'PICKING') AND w.cutoff_at IS NOT NULL",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let now = chrono::Utc::now();
    let exceptions = waves
        .into_iter()
        .filter(|(_, warehouse_id, _, cutoff, left)| {
            let margin = app_state.get_setting_as_i64_or_default(*warehouse_id, "wave_risk_margin_min", 60);
            *left > 0 && now >= *cutoff - chrono::Duration::minutes(margin)
        })
        .map(|(id, warehouse_id, name, cutoff, left)| {
            ExceptionDto::new(
                format!("Wave {name} has {left} picks left and is due by {}", cutoff.format("%Y-%m-%d %H:%M")),
                warehouse_id,
                ExceptionLevel::Warning,
                ExceptionCode::WaveAtRisk,
                id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// Lots in a cross-dock lane (design.md §17.8) for longer than `cross_dock_stale_hours`.
async fn cross_dock_stale(app_state: &AppState) -> Result<usize, DbError> {
    let lots: Vec<(i64, i64, String, i64, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT l.id, l.warehouse_id, l.sku, l.item_qty, ss.name,
            COALESCE((SELECT MAX(cd.created_at) FROM cross_docks cd WHERE cd.lot_id = l.id), l.updated_at) AS since
         FROM lots l JOIN storage_space ss ON ss.id = l.storage_id
         WHERE l.active AND l.status = 'STORED' AND l.item_qty > 0 AND ss.space_type = 'CROSS_DOCK'",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let now = chrono::Utc::now();
    let exceptions = lots
        .into_iter()
        .filter(|(_, warehouse_id, _, _, _, since)| {
            *since < now - chrono::Duration::hours(app_state.get_setting_as_i64_or_default(*warehouse_id, "cross_dock_stale_hours", 4))
        })
        .map(|(id, warehouse_id, sku, qty, lane, since)| {
            ExceptionDto::new(
                format!("{qty} of {sku} has waited in cross-dock lane {lane} since {}", since.format("%Y-%m-%d %H:%M")),
                warehouse_id,
                ExceptionLevel::Warning,
                ExceptionCode::CrossDockStale,
                id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// A QC hold: its id, warehouse, SKU, quantity, lot code and when it was placed.
type QcHoldRow = (i64, i64, String, i64, Option<String>, chrono::DateTime<chrono::Utc>);

/// Lots waiting for their QC inspection longer than `qc_overdue_hours` (design.md §16.4).
async fn qc_overdue(app_state: &AppState) -> Result<usize, DbError> {
    let holds: Vec<QcHoldRow> = sqlx::query_as(
        "SELECT h.id, COALESCE(l.warehouse_id, 0), l.sku, l.item_qty, l.scan_code, h.placed_at
         FROM inventory_holds h JOIN lots l ON l.id = h.scope_id
         WHERE h.status = 'ACTIVE' AND h.active AND h.scope_type = 'LOT' AND h.reason = 'QC_PENDING' AND l.active AND l.status IN ('RECEIVED', 'STORED')",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let now = chrono::Utc::now();
    let exceptions = holds
        .into_iter()
        .filter(|(_, warehouse_id, _, _, _, since)| *since < now - chrono::Duration::hours(app_state.get_setting_as_i64_or_default(*warehouse_id, "qc_overdue_hours", 24)))
        .map(|(id, warehouse_id, sku, qty, lot, since)| {
            ExceptionDto::new(
                format!("{qty} {sku} (lot {}) has waited for QC since {}", lot.unwrap_or_default(), since.format("%Y-%m-%d %H:%M")),
                warehouse_id,
                ExceptionLevel::Warning,
                ExceptionCode::QcOverdue,
                id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// Transfers still in transit past their expected date plus `transfer_overdue_grace_hours`
/// (design.md §16.5). Raised in the receiving warehouse.
async fn transfer_overdue(app_state: &AppState) -> Result<usize, DbError> {
    let transfers: Vec<(i64, i64, i64, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT id, from_warehouse_id, to_warehouse_id, expected_date FROM transfers
         WHERE status = 'IN_TRANSIT' AND active AND expected_date IS NOT NULL",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let now = chrono::Utc::now();
    let exceptions = transfers
        .into_iter()
        .filter(|(_, _, to, expected)| {
            *expected + chrono::Duration::hours(app_state.get_setting_as_i64_or_default(*to, "transfer_overdue_grace_hours", 24)) < now
        })
        .map(|(id, from, to, expected)| {
            ExceptionDto::new(
                format!("Transfer {id} from warehouse {from} was expected {}", expected.format("%Y-%m-%d %H:%M")),
                to,
                ExceptionLevel::Warning,
                ExceptionCode::TransferOverdue,
                id,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// Returned lots waiting for their disposition longer than `return_disposition_overdue_hours`
/// (design.md §18.2), and RMAs past their expiry with nothing received (housekeeping, no
/// exception).
async fn return_not_dispositioned(app_state: &AppState) -> Result<usize, DbError> {
    if let Err(e) = crate::returns::rma::expire(app_state).await {
        log::warn!("Couldn't expire RMAs: {e:?}");
    }
    let waiting: Vec<(i64, i64, String, i64, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT l.id, COALESCE(l.warehouse_id, 0), l.sku, l.item_qty, r.rma_number, x.received_at
         FROM inventory_holds h JOIN lots l ON l.id = h.scope_id JOIN rma_receipts x ON x.id = l.rma_receipt_id JOIN rma_lines rl ON rl.id = x.rma_line_id
         JOIN rmas r ON r.id = rl.rma_id
         WHERE h.scope_type = 'LOT' AND h.reason = 'RETURN_PENDING' AND h.status = 'ACTIVE' AND h.active AND l.active AND l.status IN ('RECEIVED', 'STORED')",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let now = chrono::Utc::now();
    let exceptions = waiting
        .into_iter()
        .filter(|(_, wh, _, _, _, since)| *since < now - chrono::Duration::hours(app_state.get_setting_as_i64_or_default(*wh, "return_disposition_overdue_hours", 48)))
        .map(|(lot, wh, sku, qty, rma, since)| {
            ExceptionDto::new(
                format!("{qty} {sku} returned on {rma} (lot {lot}) have waited for a disposition since {}", since.format("%Y-%m-%d %H:%M")),
                wh,
                ExceptionLevel::Warning,
                ExceptionCode::ReturnNotDispositioned,
                lot,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// Stock on an RTV_PENDING hold, not on a vendor return, for longer than `rtv_pending_days`
/// (design.md §18.3).
async fn rtv_pending_stale(app_state: &AppState) -> Result<usize, DbError> {
    let waiting: Vec<(i64, i64, String, i64, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT l.id, COALESCE(l.warehouse_id, 0), l.sku, l.item_qty, h.updated_at
         FROM inventory_holds h JOIN lots l ON l.id = h.scope_id
         WHERE h.scope_type = 'LOT' AND h.reason = 'RTV_PENDING' AND h.status = 'ACTIVE' AND h.active AND l.active AND l.status IN ('RECEIVED', 'STORED')
           AND h.updated_at IS NOT NULL
           AND NOT EXISTS (SELECT 1 FROM vendor_return_lines vl JOIN vendor_returns v ON v.id = vl.vendor_return_id
                           WHERE vl.lot_id = l.id AND v.status IN ('DRAFT', 'PICKING') AND v.active)",
    )
    .fetch_all(&app_state.pool)
    .await?;
    let now = chrono::Utc::now();
    let exceptions = waiting
        .into_iter()
        .filter(|(_, wh, _, _, since)| *since < now - chrono::Duration::days(app_state.get_setting_as_i64_or_default(*wh, "rtv_pending_days", 14)))
        .map(|(lot, wh, sku, qty, since)| {
            ExceptionDto::new(
                format!("{qty} {sku} (lot {lot}) have waited to go back to the vendor since {}", since.format("%Y-%m-%d")),
                wh,
                ExceptionLevel::Warning,
                ExceptionCode::RtvPendingStale,
                lot,
            )
        })
        .collect();
    raise(app_state, exceptions).await
}

/// Tasks in progress longer than `task_stalled_minutes` since they were started or resumed, or
/// paused that long and still claimed (design.md §21.1, KI-95). Raised once per task.
async fn task_stalled(app_state: &AppState) -> Result<usize, DbError> {
    let mut conn = app_state.pool.acquire().await?;
    let stalled = crate::tasks::floor::stalled(&mut conn, |wh| app_state.get_setting_as_i64_or_default(wh, "task_stalled_minutes", 30)).await?;
    drop(conn);
    let exceptions = stalled
        .into_iter()
        .map(|s| {
            let message = if s.paused {
                format!("{} (task {}) has been paused by {} for {} minutes and is still theirs: reassign it if they have gone", s.title, s.id, s.who, s.minutes)
            } else {
                format!("{} (task {}) has been in progress with {} for {} minutes", s.title, s.id, s.who, s.minutes)
            };
            ExceptionDto::new(message, s.warehouse_id, ExceptionLevel::Warning, ExceptionCode::TaskStalled, s.id)
        })
        .collect();
    raise(app_state, exceptions).await
}

/// Workers clocked in with no task in progress, no indirect activity and nothing recorded for
/// `worker_idle_minutes` (0 turns it off; design.md §21.2). Raised once per idle spell; closed
/// as soon as they are busy again. Also settles finished tasks and refreshes the historical
/// labor standards, which are kept by the same run.
async fn worker_idle(app_state: &AppState) -> Result<usize, DbError> {
    let mut conn = app_state.pool.acquire().await?;
    crate::labor::service::settle(&mut conn).await?;
    let made = crate::labor::service::refresh_historical(&mut conn, |wh| app_state.get_setting_as_i64_or_default(wh, "labor_history_days", 30)).await?;
    if made > 0 {
        info!("......Refreshed {made} historical labor standards");
    }
    let idle = crate::labor::service::idle_workers(&mut conn).await?;
    let open: Vec<i64> = query_scalar("SELECT ref_id FROM exceptions WHERE code = ? AND status = 'NEW' AND active")
        .bind(ExceptionCode::WorkerIdle as i32)
        .fetch_all(&mut *conn)
        .await?;
    for user_id in open.iter().filter(|id| !idle.iter().any(|w| w.user_id == **id)) {
        crate::labor::service::close_idle(&mut conn, *user_id, "Back at work").await?;
    }
    drop(conn);
    let exceptions = idle
        .into_iter()
        .filter_map(|w| {
            let warehouse_id = w.warehouse_id?;
            let limit = app_state.get_setting_as_i64_or_default(warehouse_id, "worker_idle_minutes", 15);
            (limit > 0 && w.minutes >= limit).then(|| {
                ExceptionDto::new(
                    format!("{} has been clocked in with nothing going on for {} minutes", w.name, w.minutes),
                    warehouse_id,
                    ExceptionLevel::Warning,
                    ExceptionCode::WorkerIdle,
                    w.user_id,
                )
            })
        })
        .collect();
    raise(app_state, exceptions).await
}

pub async fn operations_rules(app_state: &AppState) -> Result<(), DbError> {
    info!("..Running Operations Rules");
    let added = low_stock(app_state).await?
        + temperature_mismatch(app_state).await?
        + missed_clock_in(app_state).await?
        + dock_over_capacity(app_state).await?
        + dock_idle(app_state).await?
        + not_put_away(app_state).await?
        + empty_load(app_state).await?
        + ledger_mismatch(app_state).await?
        + order_late(app_state).await?
        + wave_at_risk(app_state).await?
        + cross_dock_stale(app_state).await?
        + qc_overdue(app_state).await?
        + transfer_overdue(app_state).await?
        + return_not_dispositioned(app_state).await?
        + rtv_pending_stale(app_state).await?
        + task_stalled(app_state).await?
        + worker_idle(app_state).await?;
    let (replenished, no_reserve) = crate::replenishment::replenish_all(app_state).await?;
    let added = added + no_reserve;
    if replenished > 0 {
        info!("......Created {replenished} replenishment tasks");
    }
    let counts = crate::cycle_counts::schedule_due_counts(app_state).await?;
    crate::mobile::work::prune_requests(&app_state.pool).await?;
    info!("......Added {added} new exceptions and scheduled {counts} cycle counts");
    Ok(())
}

