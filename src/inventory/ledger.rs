//! The inventory ledger (agent_docs/design.md §16.1): one `inventory_transactions` row for every
//! change to a lot's quantity, location or status.
//!
//! Every write path takes a [`LotSnapshot`] of the lots it is about to change, makes the change,
//! takes another snapshot and calls [`record`] in the same database transaction. `record` works
//! out the change in on-hand stock from the two snapshots, so the ledger balances by
//! construction: per lot, `SUM(qty_delta)` is its quantity while it is on hand (RECEIVED,
//! STORED, PICKED) and 0 otherwise.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::{query, query_as, FromRow, SqliteConnection, SqlitePool};
use utoipa::ToSchema;

use crate::common::DbError;

/// Ledger SQL is assembled from constants in this file, never from user input.
fn dyn_sql(sql: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(sql)
}

/// `inventory_transactions.txn_type` values.
pub mod txn_type {
    /// A pallet was unloaded: its lots came into stock. Also the opening balance of stock that
    /// existed before the ledger (reason `OPENING_BALANCE`).
    pub const RECEIVE: &str = "RECEIVE";
    /// Received stock was stored in a location.
    pub const PUTAWAY: &str = "PUTAWAY";
    /// Stored stock moved to another location.
    pub const MOVE: &str = "MOVE";
    /// Stock was picked onto an outbound pallet (a partial pick splits the lot: the source lot
    /// goes down and the picked lot comes up).
    pub const PICK: &str = "PICK";
    /// A shipping load was completed: its lots left the building.
    pub const SHIP: &str = "SHIP";
    /// A cycle count's variance was accepted.
    pub const COUNT: &str = "COUNT";
    /// Stock was disposed of (an expired lot).
    pub const DISPOSE: &str = "DISPOSE";
    /// A stock adjustment with a reason code was posted (design.md §16.3).
    pub const ADJUST: &str = "ADJUST";
    /// A hold was placed on the lot (quantity unchanged; for the audit trail, design.md §16.4).
    pub const HOLD: &str = "HOLD";
    /// A hold on the lot was released (quantity unchanged).
    pub const RELEASE: &str = "RELEASE";
    /// A transfer left the sending warehouse: its lots went in transit (design.md §16.5).
    pub const TRANSFER_OUT: &str = "TRANSFER_OUT";
    /// A transferred pallet was received in the other warehouse.
    pub const TRANSFER_IN: &str = "TRANSFER_IN";
    /// A kit was built: components consumed, the kit lot made (design.md §16.9).
    pub const KIT_BUILD: &str = "KIT_BUILD";
    /// Kits were broken back into their components.
    pub const KIT_BREAK: &str = "KIT_BREAK";
    /// A customer return was received against an RMA (design.md §18.1), valued at what it
    /// shipped at.
    pub const RETURN: &str = "RETURN";
    /// A returned lot was restocked as a graded item: one row out of the original SKU and one
    /// into the graded SKU, on the same lot (decision D3).
    pub const RETURN_REGRADE: &str = "RETURN_REGRADE";
    /// Stock left for its vendor on a vendor return (design.md §18.3); not a SHIP.
    pub const RTV: &str = "RTV";

    /// Picked stock was put back in a location before it shipped (KI-67): the PICK undone.
    pub const UNPICK: &str = "UNPICK";

    pub const ALL: [&str; 18] =
        [RECEIVE, PUTAWAY, MOVE, PICK, SHIP, COUNT, DISPOSE, ADJUST, HOLD, RELEASE, TRANSFER_OUT, TRANSFER_IN, KIT_BUILD, KIT_BREAK, RETURN, RETURN_REGRADE, RTV, UNPICK];
}

/// What a transaction points at (`ref_type`).
pub mod ref_type {
    pub const LOAD: &str = "LOAD";
    pub const PALLET: &str = "PALLET";
    pub const PICK: &str = "PICK";
    pub const CYCLE_COUNT: &str = "CYCLE_COUNT";
    pub const EXCEPTION: &str = "EXCEPTION";
    pub const ADJUSTMENT: &str = "ADJUSTMENT";
    pub const HOLD: &str = "HOLD";
    /// A move asked for on the handheld or the web (`ref_id` = the first lot moved)
    pub const MOVE: &str = "MOVE";
    pub const WORK_TASK: &str = "WORK_TASK";
    pub const TRANSFER: &str = "TRANSFER";
    /// A container nested into another (`ref_id` = the outer container)
    pub const CONTAINER: &str = "CONTAINER";
    pub const KIT_WORK_ORDER: &str = "KIT_WORK_ORDER";
    pub const RMA: &str = "RMA";
    pub const VENDOR_RETURN: &str = "VENDOR_RETURN";
}

/// The reason given to opening balances.
pub const OPENING_BALANCE: &str = "OPENING_BALANCE";

/// Lot statuses in which a lot counts as stock on hand.
pub const ON_HAND_STATUSES: [&str; 3] = ["RECEIVED", "STORED", "PICKED"];
/// SQL: `status IN (on-hand statuses)`.
const ON_HAND_SQL: &str = "status IN ('RECEIVED', 'STORED', 'PICKED')";

/// The parts of a lot the ledger follows.
#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct LotSnapshot {
    pub id: i64,
    pub warehouse_id: Option<i64>,
    pub sku: String,
    pub item_qty: i64,
    pub status: String,
    pub storage_id: Option<i64>,
}

impl LotSnapshot {
    /// The lot's quantity if it is on hand, else 0.
    pub fn on_hand(&self) -> i64 {
        if ON_HAND_STATUSES.contains(&self.status.as_str()) { self.item_qty } else { 0 }
    }
}

const SNAPSHOT_SELECT: &str = "SELECT id, warehouse_id, sku, item_qty, status, storage_id FROM lots";

/// Snapshots of the lots with these ids (missing ids are left out).
pub async fn snapshot(conn: &mut SqliteConnection, ids: &[i64]) -> Result<Vec<LotSnapshot>, DbError> {
    let mut lots = Vec::with_capacity(ids.len());
    for id in ids {
        let lot: Option<LotSnapshot> = query_as(dyn_sql(format!("{SNAPSHOT_SELECT} WHERE id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
        lots.extend(lot);
    }
    Ok(lots)
}

/// Snapshots of every lot on a pallet and the containers in it.
pub async fn snapshot_pallet(conn: &mut SqliteConnection, pallet_id: i64) -> Result<Vec<LotSnapshot>, DbError> {
    Ok(query_as(dyn_sql(format!("{SNAPSHOT_SELECT} WHERE pallet_id IN (SELECT pallet_id FROM pallet_tree_v WHERE root_id = ?) ORDER BY id"))).bind(pallet_id).fetch_all(conn).await?)
}

/// Snapshots of every lot on the pallets of a load.
pub async fn snapshot_load(conn: &mut SqliteConnection, load_id: i64) -> Result<Vec<LotSnapshot>, DbError> {
    Ok(query_as(dyn_sql(format!("{SNAPSHOT_SELECT} WHERE pallet_id IN (SELECT id FROM pallets WHERE load_id = ?) ORDER BY id")))
        .bind(load_id)
        .fetch_all(conn)
        .await?)
}

/// What caused a change, for the rows [`record`] writes.
#[derive(Debug, Clone)]
pub struct Cause<'a> {
    pub txn_type: &'a str,
    pub ref_type: &'a str,
    pub ref_id: i64,
    pub reason_code: Option<&'a str>,
    pub note: Option<String>,
    pub user_id: i64,
}

impl<'a> Cause<'a> {
    pub fn new(txn_type: &'a str, ref_type: &'a str, ref_id: i64, user_id: i64) -> Self {
        Self { txn_type, ref_type, ref_id, reason_code: None, note: None, user_id }
    }

    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn reason(mut self, reason_code: &'a str) -> Self {
        self.reason_code = Some(reason_code);
        self
    }
}

/// One ledger row worked out from a lot before and after a change.
#[derive(Debug, Clone, PartialEq)]
struct Change {
    lot: LotSnapshot,
    qty: i64,
    qty_delta: i64,
    from_storage_id: Option<i64>,
    from_status: Option<String>,
}

/// The rows for a change: one per lot whose quantity, status or location changed. A lot only in
/// `after` is new (it had nothing on hand before).
fn changes(before: &[LotSnapshot], after: &[LotSnapshot]) -> Vec<Change> {
    let before: HashMap<i64, &LotSnapshot> = before.iter().map(|l| (l.id, l)).collect();
    after
        .iter()
        .filter_map(|lot| {
            let old = before.get(&lot.id).copied();
            if old == Some(lot) {
                return None;
            }
            let qty_delta = lot.on_hand() - old.map(LotSnapshot::on_hand).unwrap_or(0);
            let qty = if qty_delta != 0 { qty_delta.abs() } else { lot.item_qty };
            Some(Change {
                lot: lot.clone(),
                qty,
                qty_delta,
                from_storage_id: old.and_then(|o| o.storage_id),
                from_status: old.map(|o| o.status.clone()),
            })
        })
        .collect()
}

/// Writes a ledger row for every lot that changed between the two snapshots; returns how many.
/// Each row is valued (design.md §16.10): `unit_cost` is the lot's cost under its warehouse's
/// costing method (a receipt: what it cost), `extended_cost` is `qty_delta` × that. Receipts
/// then move the AVERAGE running cost.
pub async fn record(conn: &mut SqliteConnection, cause: &Cause<'_>, before: &[LotSnapshot], after: &[LotSnapshot]) -> Result<usize, DbError> {
    let changes = changes(before, after);
    // (warehouse, sku) → (qty received, its cost)
    let mut received: Vec<((i64, String), (i64, f64))> = Vec::new();
    for change in &changes {
        let unit_cost = crate::costing::row_cost(&mut *conn, change.lot.id, cause.txn_type, change.qty_delta).await.map_err(flow_to_db)?;
        if change.qty_delta > 0 && crate::costing::RECEIPTS.contains(&cause.txn_type) && let Some(cost) = unit_cost {
            let key = (change.lot.warehouse_id.unwrap_or_default(), change.lot.sku.clone());
            match received.iter_mut().find(|r| r.0 == key) {
                Some(r) => {
                    r.1.0 += change.qty_delta;
                    r.1.1 += change.qty_delta as f64 * cost;
                }
                None => received.push((key, (change.qty_delta, change.qty_delta as f64 * cost))),
            }
        }
        query(
            "INSERT INTO inventory_transactions
                (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, from_storage_id, to_storage_id, from_status, to_status,
                 reason_code, ref_type, ref_id, note, created_by, unit_cost, extended_cost)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(change.lot.warehouse_id.unwrap_or_default())
        .bind(cause.txn_type)
        .bind(&change.lot.sku)
        .bind(change.lot.id)
        .bind(change.qty)
        .bind(change.qty_delta)
        .bind(change.from_storage_id)
        .bind(change.lot.storage_id)
        .bind(&change.from_status)
        .bind(&change.lot.status)
        .bind(cause.reason_code)
        .bind(cause.ref_type)
        .bind(cause.ref_id)
        .bind(&cause.note)
        .bind(cause.user_id)
        .bind(unit_cost)
        .bind(unit_cost.map(|c| ((change.qty_delta as f64 * c) * 100.0).round() / 100.0))
        .execute(&mut *conn)
        .await?;
    }
    for ((warehouse_id, sku), (qty, value)) in received {
        crate::costing::receive_into_average(&mut *conn, warehouse_id, &sku, qty, value / qty as f64).await.map_err(flow_to_db)?;
    }
    Ok(changes.len())
}

fn flow_to_db(e: crate::common::FlowError) -> DbError {
    match e {
        crate::common::FlowError::Db(e) => e,
        other => format!("{other:?}").into(),
    }
}

/// Writes a row with no quantity change for each lot (a hold placed or released): the lot's
/// quantity, status and location stay as they are, so the ledger still balances.
pub async fn mark(conn: &mut SqliteConnection, cause: &Cause<'_>, lots: &[LotSnapshot]) -> Result<usize, DbError> {
    for lot in lots {
        query(
            "INSERT INTO inventory_transactions
                (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, from_storage_id, to_storage_id, from_status, to_status,
                 reason_code, ref_type, ref_id, note, created_by)
            VALUES (?, ?, ?, ?, ?, 0, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(lot.warehouse_id.unwrap_or_default())
        .bind(cause.txn_type)
        .bind(&lot.sku)
        .bind(lot.id)
        .bind(lot.item_qty)
        .bind(lot.storage_id)
        .bind(lot.storage_id)
        .bind(&lot.status)
        .bind(&lot.status)
        .bind(cause.reason_code)
        .bind(cause.ref_type)
        .bind(cause.ref_id)
        .bind(&cause.note)
        .bind(cause.user_id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(lots.len())
}

/// A lot changed SKU in place (`before` and `after` are the same lot): a row taking its on-hand
/// quantity out of the old SKU and one putting it into the new one, at the same unit cost, so
/// each SKU's ledger and the lot's both balance.
pub async fn regrade(conn: &mut SqliteConnection, cause: &Cause<'_>, before: &LotSnapshot, after: &LotSnapshot) -> Result<usize, DbError> {
    let qty = before.on_hand();
    let (unit_cost, _) = crate::costing::lot_cost(&mut *conn, before.id).await.map_err(flow_to_db)?;
    for (sku, delta) in [(&before.sku, -qty), (&after.sku, qty)] {
        query(
            "INSERT INTO inventory_transactions
                (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, from_storage_id, to_storage_id, from_status, to_status,
                 reason_code, ref_type, ref_id, note, created_by, unit_cost, extended_cost)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(after.warehouse_id.unwrap_or_default())
        .bind(cause.txn_type)
        .bind(sku)
        .bind(after.id)
        .bind(qty)
        .bind(delta)
        .bind(before.storage_id)
        .bind(after.storage_id)
        .bind(&before.status)
        .bind(&after.status)
        .bind(cause.reason_code)
        .bind(cause.ref_type)
        .bind(cause.ref_id)
        .bind(&cause.note)
        .bind(cause.user_id)
        .bind(unit_cost)
        .bind(unit_cost.map(|c| ((delta as f64 * c) * 100.0).round() / 100.0))
        .execute(&mut *conn)
        .await?;
    }
    Ok(2)
}

/// Gives every on-hand lot with no ledger rows an opening balance (a RECEIVE row with reason
/// `OPENING_BALANCE`): stock that existed before the ledger, or demo data. Run at startup;
/// returns how many lots got one.
pub async fn backfill(pool: &SqlitePool) -> Result<u64, DbError> {
    let result = query(dyn_sql(format!(
        "INSERT INTO inventory_transactions
            (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, to_storage_id, to_status, reason_code, ref_type, ref_id, note, created_by)
        SELECT COALESCE(warehouse_id, 0), '{receive}', sku, id, item_qty, item_qty, storage_id, status, '{opening}', NULL, NULL,
            'Stock on hand when the ledger started', 0
        FROM lots
        WHERE {ON_HAND_SQL} AND item_qty <> 0
            AND NOT EXISTS (SELECT 1 FROM inventory_transactions t WHERE t.lot_id = lots.id)",
        receive = txn_type::RECEIVE,
        opening = OPENING_BALANCE,
    )))
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

/// A lot whose ledger doesn't add up to its quantity on hand.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LedgerMismatch {
    pub lot_id: i64,
    pub warehouse_id: i64,
    pub sku: String,
    /// The lot's quantity if on hand, else 0
    pub on_hand: i64,
    /// The sum of the lot's ledger rows
    pub ledger: i64,
}

/// Every lot whose ledger total differs from its quantity on hand. Should always be empty.
pub async fn mismatches(conn: &mut SqliteConnection) -> Result<Vec<LedgerMismatch>, DbError> {
    Ok(query_as(dyn_sql(format!(
        "SELECT l.id AS lot_id, COALESCE(l.warehouse_id, 0) AS warehouse_id, l.sku,
            CASE WHEN l.{ON_HAND_SQL} THEN l.item_qty ELSE 0 END AS on_hand,
            COALESCE((SELECT SUM(t.qty_delta) FROM inventory_transactions t WHERE t.lot_id = l.id), 0) AS ledger
        FROM lots l
        WHERE CASE WHEN l.{ON_HAND_SQL} THEN l.item_qty ELSE 0 END
            <> COALESCE((SELECT SUM(t.qty_delta) FROM inventory_transactions t WHERE t.lot_id = l.id), 0)
        ORDER BY l.id"
    )))
    .fetch_all(conn)
    .await?)
}

/// A ledger row, for the API.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InventoryTransaction {
    pub id: i64,
    pub warehouse_id: i64,
    /// RECEIVE, PUTAWAY, MOVE, PICK, SHIP, COUNT or DISPOSE
    pub txn_type: String,
    pub sku: String,
    pub lot_id: i64,
    /// How much the row is about: the size of the change, or the lot's quantity for a move
    pub qty: i64,
    /// The change in stock on hand (signed)
    pub qty_delta: i64,
    pub from_storage_id: Option<i64>,
    pub from_storage_name: Option<String>,
    pub to_storage_id: Option<i64>,
    pub to_storage_name: Option<String>,
    pub from_status: Option<String>,
    pub to_status: Option<String>,
    pub reason_code: Option<String>,
    /// LOAD, PALLET, PICK, CYCLE_COUNT or EXCEPTION
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
    pub note: Option<String>,
    /// The cost per base unit the row is valued at (design.md §16.10)
    pub unit_cost: Option<f64>,
    /// `qtyDelta` × `unitCost`
    pub extended_cost: Option<f64>,
    pub created_at: String,
    pub created_by: i64,
    pub created_by_name: Option<String>,
    /// For a SKU's ledger: its stock on hand in this warehouse after this row
    #[sqlx(default)]
    pub balance_after: Option<i64>,
}

/// Filters for [`find_transactions`].
#[derive(Debug, Clone, Default)]
pub struct TransactionFilter {
    pub warehouse_id: i64,
    pub sku: Option<String>,
    pub lot_id: Option<i64>,
    pub txn_type: Option<String>,
    /// Inclusive, `YYYY-MM-DD` or a timestamp
    pub from: Option<String>,
    /// Inclusive day, `YYYY-MM-DD` or a timestamp
    pub to: Option<String>,
}

const TRANSACTION_SELECT: &str = "SELECT t.id, t.warehouse_id, t.txn_type, t.sku, t.lot_id, t.qty, t.qty_delta,
        t.from_storage_id, fs.name AS from_storage_name, t.to_storage_id, ts.name AS to_storage_name,
        t.from_status, t.to_status, t.reason_code, t.ref_type, t.ref_id, t.note, t.unit_cost, t.extended_cost,
        strftime('%Y-%m-%dT%H:%M:%SZ', t.created_at) AS created_at, t.created_by,
        NULLIF(TRIM(COALESCE(u.first_name, '') || ' ' || COALESCE(u.last_name, '')), '') AS created_by_name
    FROM {table} t
    LEFT JOIN storage_space fs ON fs.id = t.from_storage_id
    LEFT JOIN storage_space ts ON ts.id = t.to_storage_id
    LEFT JOIN users u ON u.id = t.created_by";

/// The filter as SQL conditions on `t` and their parameters.
fn filter_sql(filter: &TransactionFilter) -> (String, Vec<crate::retention::Bind>) {
    use crate::retention::Bind;
    let mut conditions = vec!["(? = 0 OR t.warehouse_id = ?)".to_string()];
    let mut binds = vec![Bind::Int(filter.warehouse_id), Bind::Int(filter.warehouse_id)];
    if let Some(sku) = &filter.sku {
        conditions.push("t.sku = ?".into());
        binds.push(Bind::Text(sku.clone()));
    }
    if let Some(lot_id) = filter.lot_id {
        conditions.push("t.lot_id = ?".into());
        binds.push(Bind::Int(lot_id));
    }
    if let Some(txn_type) = &filter.txn_type {
        conditions.push("t.txn_type = ?".into());
        binds.push(Bind::Text(txn_type.clone()));
    }
    if let Some(from) = &filter.from {
        conditions.push("t.created_at >= ?".into());
        binds.push(Bind::Text(from.clone()));
    }
    if let Some(to) = &filter.to {
        conditions.push(format!("t.created_at < {}", crate::sql::plus_one_day("?")));
        binds.push(Bind::Text(to.clone()));
    }
    (conditions.join(" AND "), binds)
}

fn bind_all<'q, O>(mut q: sqlx::query::QueryAs<'q, sqlx::Sqlite, O, <sqlx::Sqlite as sqlx::Database>::Arguments>, binds: &[crate::retention::Bind]) -> sqlx::query::QueryAs<'q, sqlx::Sqlite, O, <sqlx::Sqlite as sqlx::Database>::Arguments> {
    for b in binds {
        q = match b {
            crate::retention::Bind::Int(v) => q.bind(*v),
            crate::retention::Bind::Text(v) => q.bind(v.clone()),
        };
    }
    q
}

/// The ledger rows matching the filter, newest first, a page at a time; with the total count.
pub async fn find_transactions(pool: &SqlitePool, filter: &TransactionFilter, page: i64, page_size: i64) -> Result<(Vec<InventoryTransaction>, i64), DbError> {
    let (where_sql, binds) = filter_sql(filter);
    let total: (i64,) = bind_all(query_as(dyn_sql(format!("SELECT COUNT(*) FROM inventory_transactions t WHERE {where_sql}"))), &binds)
        .fetch_one(pool)
        .await?;
    let select = TRANSACTION_SELECT.replace("{table}", "inventory_transactions");
    let rows: Vec<InventoryTransaction> = bind_all(query_as(dyn_sql(format!("{select} WHERE {where_sql} ORDER BY t.id DESC LIMIT ? OFFSET ?"))), &binds)
        .bind(page_size)
        .bind(page.max(0) * page_size)
        .fetch_all(pool)
        .await?;
    Ok((rows, total.0))
}

/// The same, with the rows moved to the archive (design.md §24.3): slower, as every archive file
/// of the tenant is read. At most `cap` rows are considered.
pub async fn find_transactions_with_archive(app: &crate::common::AppState, filter: &TransactionFilter, page: i64, page_size: i64, cap: i64) -> Result<(Vec<InventoryTransaction>, i64), DbError> {
    if crate::retention::archive_years(app).is_empty() {
        return find_transactions(&app.pool, filter, page, page_size).await;
    }
    let (mut rows, live_total) = find_transactions(&app.pool, filter, 0, cap).await?;
    let (where_sql, mut binds) = filter_sql(filter);
    binds.push(crate::retention::Bind::Int(cap));
    let archived: Vec<InventoryTransaction> =
        crate::retention::read_archive(app, "inventory_transactions", &format!("{TRANSACTION_SELECT} WHERE {where_sql} ORDER BY t.id DESC LIMIT ?"), &binds)
            .await
            .map_err(DbError::from)?;
    let total = live_total + archived.len() as i64;
    rows.extend(archived);
    rows.sort_by(|a, b| b.id.cmp(&a.id));
    let start = (page.max(0) * page_size) as usize;
    Ok((rows.into_iter().skip(start).take(page_size as usize).collect(), total))
}

/// A SKU's stock on hand in one warehouse, from the ledger and from the lots (they should match).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LedgerBalance {
    pub warehouse_id: i64,
    pub ledger: i64,
    pub on_hand: i64,
}

/// A SKU's ledger: balances per warehouse and the latest rows (newest first) with the running
/// balance in their warehouse after each.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkuLedger {
    pub sku: String,
    pub balances: Vec<LedgerBalance>,
    pub transactions: Vec<InventoryTransaction>,
}

pub async fn sku_ledger(pool: &SqlitePool, sku: &str, warehouse_id: i64, limit: i64) -> Result<SkuLedger, DbError> {
    let balances: Vec<LedgerBalance> = query_as(dyn_sql(format!(
        "SELECT w.warehouse_id,
            COALESCE((SELECT SUM(t.qty_delta) FROM inventory_transactions t WHERE t.sku = ?1 AND t.warehouse_id = w.warehouse_id), 0) AS ledger,
            COALESCE((SELECT SUM(l.item_qty) FROM lots l WHERE l.sku = ?1 AND COALESCE(l.warehouse_id, 0) = w.warehouse_id AND l.{ON_HAND_SQL}), 0) AS on_hand
        FROM (SELECT DISTINCT warehouse_id FROM inventory_transactions WHERE sku = ?1
              UNION SELECT DISTINCT COALESCE(warehouse_id, 0) FROM lots WHERE sku = ?1 AND {ON_HAND_SQL}) w
        WHERE (?2 = 0 OR w.warehouse_id = ?2)
        ORDER BY w.warehouse_id"
    )))
    .bind(sku)
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;

    let mut transactions: Vec<InventoryTransaction> = query_as(dyn_sql(format!(
        "{} WHERE t.sku = ? AND (? = 0 OR t.warehouse_id = ?) ORDER BY t.id DESC LIMIT ?",
        TRANSACTION_SELECT.replace("{table}", "inventory_transactions")
    )))
    .bind(sku)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    // Walk back from each warehouse's ledger balance to give every row its balance after.
    let mut running: HashMap<i64, i64> = balances.iter().map(|b| (b.warehouse_id, b.ledger)).collect();
    for txn in transactions.iter_mut() {
        let balance = running.entry(txn.warehouse_id).or_insert(0);
        txn.balance_after = Some(*balance);
        *balance -= txn.qty_delta;
    }
    Ok(SkuLedger { sku: sku.to_string(), balances, transactions })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(id: i64, qty: i64, status: &str, storage: Option<i64>) -> LotSnapshot {
        LotSnapshot { id, warehouse_id: Some(1), sku: "SKU".into(), item_qty: qty, status: status.into(), storage_id: storage }
    }

    #[test]
    fn receiving_brings_stock_on_hand() {
        let rows = changes(&[lot(1, 10, "INCOMING", None)], &[lot(1, 10, "RECEIVED", None)]);
        assert_eq!(rows.len(), 1);
        assert_eq!((rows[0].qty, rows[0].qty_delta), (10, 10));
        assert_eq!(rows[0].from_status.as_deref(), Some("INCOMING"));
    }

    #[test]
    fn a_move_changes_nothing_on_hand() {
        let rows = changes(&[lot(1, 10, "STORED", Some(3))], &[lot(1, 10, "STORED", Some(4))]);
        assert_eq!((rows[0].qty, rows[0].qty_delta), (10, 0));
        assert_eq!((rows[0].from_storage_id, rows[0].lot.storage_id), (Some(3), Some(4)));
    }

    #[test]
    fn a_split_balances_and_unchanged_lots_are_skipped() {
        let before = [lot(1, 10, "STORED", Some(3)), lot(2, 5, "STORED", Some(3))];
        let after = [lot(1, 6, "STORED", Some(3)), lot(2, 5, "STORED", Some(3)), lot(9, 4, "PICKED", None)];
        let rows = changes(&before, &after);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows.iter().map(|r| r.qty_delta).sum::<i64>(), 0);
        assert_eq!(rows[1].from_status, None);
    }

    #[test]
    fn leaving_stock_takes_it_off_hand() {
        let rows = changes(&[lot(1, 10, "PICKED", None)], &[lot(1, 10, "SHIPPED", None)]);
        assert_eq!((rows[0].qty, rows[0].qty_delta), (10, -10));
        let rows = changes(&[lot(1, 10, "INCOMING", None)], &[lot(1, 10, "EXPIRED", None)]);
        assert_eq!(rows[0].qty_delta, 0);
    }
}
