//! Costing by lot (agent_docs/design.md §16.10): each warehouse values stock by STANDARD (the
//! item's unit cost), FIFO (each lot's own receipt cost: specific identification, decision D3)
//! or AVERAGE (a running average per SKU, updated on each receipt). The view `lot_costs_v`
//! gives every lot's cost under its warehouse's method; the ledger, valuation and adjustments
//! read it.

use sqlx::{query, query_as, query_scalar, SqliteConnection};

use crate::common::FlowResult;
use crate::inventory::ledger::{txn_type, ON_HAND_STATUSES};

pub const STANDARD: &str = "STANDARD";
pub const FIFO: &str = "FIFO";
pub const AVERAGE: &str = "AVERAGE";
pub const METHODS: [&str; 3] = [STANDARD, FIFO, AVERAGE];

/// Ledger types that bring new value in: valued at what the stock cost, and they move the
/// running average.
pub const RECEIPTS: [&str; 5] = [txn_type::RECEIVE, txn_type::TRANSFER_IN, txn_type::KIT_BUILD, txn_type::KIT_BREAK, txn_type::RETURN];

/// A warehouse's costing method.
pub async fn method(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<String> {
    Ok(query_scalar::<_, String>("SELECT value FROM settings WHERE name = 'costing_method' AND active AND warehouse_id IN (?, 0) ORDER BY warehouse_id DESC LIMIT 1")
        .bind(warehouse_id)
        .fetch_optional(&mut *conn)
        .await?
        .unwrap_or_else(|| STANDARD.to_string()))
}

/// A lot's cost per base unit now: (under its method, at receipt).
pub async fn lot_cost(conn: &mut SqliteConnection, lot_id: i64) -> FlowResult<(Option<f64>, Option<f64>)> {
    Ok(query_as("SELECT unit_cost, receipt_cost FROM lot_costs_v WHERE lot_id = ?").bind(lot_id).fetch_optional(&mut *conn).await?.unwrap_or((None, None)))
}

/// The cost a ledger row is valued at: a receipt at what the stock cost, anything else at the
/// lot's cost under the method.
pub async fn row_cost(conn: &mut SqliteConnection, lot_id: i64, txn: &str, qty_delta: i64) -> FlowResult<Option<f64>> {
    let (now, receipt) = lot_cost(&mut *conn, lot_id).await?;
    Ok(if qty_delta > 0 && RECEIPTS.contains(&txn) { receipt } else { now })
}

/// AVERAGE: folds a receipt of `qty` at `cost` into the SKU's running average in the warehouse.
/// Called after the receipt is in stock; what was there before keeps its average (or the
/// item's cost when there is none yet).
pub async fn receive_into_average(conn: &mut SqliteConnection, warehouse_id: i64, sku: &str, qty: i64, cost: f64) -> FlowResult<()> {
    if qty <= 0 || method(&mut *conn, warehouse_id).await? != AVERAGE {
        return Ok(());
    }
    let on_hand: i64 = query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT COALESCE(SUM(item_qty), 0) FROM lots WHERE warehouse_id = ? AND sku = ? AND active AND status IN ('{}')",
        ON_HAND_STATUSES.join("', '")
    )))
    .bind(warehouse_id)
    .bind(sku)
    .fetch_one(&mut *conn)
    .await?;
    let before = (on_hand - qty).max(0);
    let old: Option<f64> = query_scalar("SELECT avg_cost FROM average_costs WHERE warehouse_id = ? AND sku = ?")
        .bind(warehouse_id)
        .bind(sku)
        .fetch_optional(&mut *conn)
        .await?;
    let old = match old {
        Some(c) => Some(c),
        None => query_scalar::<_, Option<f64>>("SELECT CAST(unit_cost AS REAL) FROM items WHERE sku = ?").bind(sku).fetch_optional(&mut *conn).await?.flatten(),
    };
    let avg = match old {
        Some(old) if before > 0 => (before as f64 * old + qty as f64 * cost) / (before + qty) as f64,
        _ => cost,
    };
    query(
        "INSERT INTO average_costs (warehouse_id, sku, avg_cost) VALUES (?, ?, ?)
         ON CONFLICT (warehouse_id, sku) DO UPDATE SET avg_cost = excluded.avg_cost, updated_at = CURRENT_TIMESTAMP",
    )
    .bind(warehouse_id)
    .bind(sku)
    .bind(avg)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Sets lots' own cost to their cost now under the method, so it travels with them (a
/// transfer to another warehouse).
pub async fn fix_cost(conn: &mut SqliteConnection, lot_ids: &[i64]) -> FlowResult<()> {
    for id in lot_ids {
        let (now, _) = lot_cost(&mut *conn, *id).await?;
        query("UPDATE lots SET unit_cost = COALESCE(?, unit_cost) WHERE id = ?").bind(now).bind(id).execute(&mut *conn).await?;
    }
    Ok(())
}
