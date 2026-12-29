//! Transfers between warehouses (agent_docs/design.md §16.5).
//!
//! DRAFT → PICKING: a shipping load in the sending warehouse gets the transfer's lines and is
//! allocated by FEFO; the floor picks it like any load. PICKING → IN_TRANSIT ("ship"): the picked
//! lots leave the sending warehouse (TRANSFER_OUT ledger rows, counted in neither warehouse), the
//! shipping load is completed, and a receiving load with the same pallets and lots is created in
//! the other warehouse. Receiving its pallets there writes TRANSFER_IN rows; when the last one is
//! received the transfer is RECEIVED. A transfer can be cancelled until it ships.

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::inventory::ledger;
use crate::loads::lot_status;
use crate::picking::Shortage;

pub mod status {
    pub const DRAFT: &str = "DRAFT";
    pub const PICKING: &str = "PICKING";
    pub const IN_TRANSIT: &str = "IN_TRANSIT";
    pub const RECEIVED: &str = "RECEIVED";
    pub const CANCELLED: &str = "CANCELLED";
    pub const ALL: [&str; 5] = [DRAFT, PICKING, IN_TRANSIT, RECEIVED, CANCELLED];
}

/// A transfer between warehouses.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub id: i64,
    pub from_warehouse_id: i64,
    pub from_warehouse_name: Option<String>,
    pub to_warehouse_id: i64,
    pub to_warehouse_name: Option<String>,
    /// DRAFT, PICKING, IN_TRANSIT, RECEIVED or CANCELLED
    pub status: String,
    pub ship_date: Option<chrono::DateTime<chrono::Utc>>,
    pub expected_date: Option<chrono::DateTime<chrono::Utc>>,
    pub carrier: Option<String>,
    pub note: Option<String>,
    /// The load it is picked onto in the sending warehouse
    pub shipping_load_id: Option<i64>,
    /// The load it is received from in the other warehouse
    pub receiving_load_id: Option<i64>,
    pub shipped_at: Option<chrono::DateTime<chrono::Utc>>,
    pub received_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Past its expected date and not yet received
    pub overdue: bool,
    #[sqlx(skip)]
    pub lines: Vec<TransferLine>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransferLine {
    pub id: i64,
    pub sku: String,
    pub name: Option<String>,
    /// Base units asked for
    pub qty: i64,
    /// Allocated on the shipping load
    pub allocated: i64,
    /// Picked onto the shipping load
    pub picked: i64,
}

/// A line of a new transfer.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransferLineDto {
    pub sku: String,
    pub qty: i64,
    /// The unit `qty` is in (the base unit when left out)
    pub uom: Option<String>,
}

/// A new transfer (`POST /transfers`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransferDto {
    pub from_warehouse_id: i64,
    pub to_warehouse_id: i64,
    pub ship_date: Option<chrono::DateTime<chrono::Utc>>,
    pub expected_date: Option<chrono::DateTime<chrono::Utc>>,
    pub carrier: Option<String>,
    pub note: Option<String>,
    pub lines: Vec<TransferLineDto>,
}

/// A status change (`PUT /transfers/{id}/status`): PICKING, IN_TRANSIT or CANCELLED.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransferStatusDto {
    pub status: String,
}

/// The result of a status change.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransferChange {
    pub transfer: Transfer,
    /// What couldn't be allocated, when picking starts
    pub shortages: Vec<Shortage>,
}

const SELECT: &str = "SELECT t.id, t.from_warehouse_id, fw.name AS from_warehouse_name, t.to_warehouse_id, tw.name AS to_warehouse_name,
        t.status, t.ship_date, t.expected_date, t.carrier, t.note, t.shipping_load_id, t.receiving_load_id, t.shipped_at, t.received_at,
        t.created_at,
        (t.status IN ('DRAFT', 'PICKING', 'IN_TRANSIT') AND t.expected_date IS NOT NULL AND datetime(t.expected_date) < datetime('now')) AS overdue
    FROM transfers t
    LEFT JOIN warehouses fw ON fw.id = t.from_warehouse_id
    LEFT JOIN warehouses tw ON tw.id = t.to_warehouse_id
    WHERE t.active";

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

async fn with_lines(conn: &mut SqliteConnection, mut t: Transfer) -> FlowResult<Transfer> {
    t.lines = query_as(
        "SELECT tl.id, tl.sku, i.name, tl.qty,
            COALESCE((SELECT SUM(p.qty) FROM picks p JOIN load_lines ll ON ll.id = p.load_line_id
                WHERE ll.load_id = ? AND ll.sku = tl.sku AND p.status IN ('PENDING', 'PICKED') AND p.active), 0) AS allocated,
            COALESCE((SELECT SUM(p.qty) FROM picks p JOIN load_lines ll ON ll.id = p.load_line_id
                WHERE ll.load_id = ? AND ll.sku = tl.sku AND p.status = 'PICKED' AND p.active), 0) AS picked
         FROM transfer_lines tl LEFT JOIN items i ON i.sku = tl.sku WHERE tl.transfer_id = ? ORDER BY tl.id",
    )
    .bind(t.shipping_load_id)
    .bind(t.shipping_load_id)
    .bind(t.id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(t)
}

pub async fn find_transfer(conn: &mut SqliteConnection, id: i64) -> FlowResult<Transfer> {
    let t: Option<Transfer> = query_as(sql(format!("{SELECT} AND t.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    with_lines(conn, t.ok_or_else(|| FlowError::NotFound(format!("Transfer {id}")))?).await
}

/// Transfers to or from a warehouse, newest first.
pub async fn find_transfers(conn: &mut SqliteConnection, warehouse_id: Option<i64>, status: Option<&str>) -> FlowResult<Vec<Transfer>> {
    let found: Vec<Transfer> = query_as(sql(format!(
        "{SELECT} AND (? IS NULL OR t.from_warehouse_id = ? OR t.to_warehouse_id = ?) AND (? IS NULL OR t.status = ?) ORDER BY t.id DESC LIMIT 500"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(status)
    .bind(status)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::with_capacity(found.len());
    for t in found {
        out.push(with_lines(conn, t).await?);
    }
    Ok(out)
}

/// Creates a DRAFT transfer; returns its id.
pub async fn create(conn: &mut SqliteConnection, dto: &TransferDto, user_id: i64) -> FlowResult<i64> {
    if dto.from_warehouse_id == dto.to_warehouse_id {
        return Err(FlowError::Invalid("A transfer goes to another warehouse".to_string()));
    }
    for wh in [dto.from_warehouse_id, dto.to_warehouse_id] {
        let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)").bind(wh).fetch_one(&mut *conn).await?;
        if !ok {
            return Err(FlowError::Invalid(format!("Unknown warehouse {wh}")));
        }
    }
    if dto.lines.is_empty() {
        return Err(FlowError::Invalid("A transfer needs at least one line".to_string()));
    }
    let mut lines = Vec::new();
    for line in &dto.lines {
        if line.qty <= 0 {
            return Err(FlowError::Invalid(format!("Line for {} needs a quantity above 0", line.sku)));
        }
        let (sku, qty) = crate::inventory::uom::to_base(&mut *conn, line.sku.trim(), None, line.uom.as_deref(), line.qty).await?;
        let known: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ? AND active)").bind(&sku).fetch_one(&mut *conn).await?;
        if !known {
            return Err(FlowError::Invalid(format!("Unknown SKU {sku}")));
        }
        lines.push((sku, qty));
    }
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO transfers (from_warehouse_id, to_warehouse_id, status, ship_date, expected_date, carrier, note, created_by, updated_by)
         VALUES (?, ?, 'DRAFT', ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(dto.from_warehouse_id)
    .bind(dto.to_warehouse_id)
    .bind(dto.ship_date)
    .bind(dto.expected_date)
    .bind(dto.carrier.as_deref().map(str::trim).filter(|c| !c.is_empty()))
    .bind(dto.note.as_deref().map(str::trim).filter(|c| !c.is_empty()))
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    for (sku, qty) in lines {
        query("INSERT INTO transfer_lines (transfer_id, sku, qty, created_by) VALUES (?, ?, ?, ?)")
            .bind(id)
            .bind(sku)
            .bind(qty)
            .bind(user_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(id)
}

/// Moves a transfer on. Returns it with any shortages from the allocation.
pub async fn change_status(conn: &mut SqliteConnection, id: i64, to: &str, user: &AuthenticatedUser) -> FlowResult<TransferChange> {
    let t = find_transfer(&mut *conn, id).await?;
    let to = to.trim().to_uppercase();
    let mut shortages = Vec::new();
    match (t.status.as_str(), to.as_str()) {
        (status::DRAFT, status::PICKING) => shortages = start_picking(&mut *conn, &t, user).await?,
        (status::PICKING, status::IN_TRANSIT) => ship(&mut *conn, &t, user).await?,
        (status::DRAFT | status::PICKING, status::CANCELLED) => cancel(&mut *conn, &t, user.user_id).await?,
        (_, status::RECEIVED) => return Err(FlowError::Invalid("A transfer is received by receiving its load in the other warehouse".to_string())),
        (from, to) if status::ALL.contains(&to) => return Err(FlowError::Invalid(format!("Transfer {id} is {from}; it can't become {to}"))),
        (_, to) => return Err(FlowError::Invalid(format!("Unknown transfer status {to}"))),
    }
    Ok(TransferChange { transfer: find_transfer(conn, id).await?, shortages })
}

/// DRAFT → PICKING: a shipping load with the transfer's lines, allocated.
async fn start_picking(conn: &mut SqliteConnection, t: &Transfer, user: &AuthenticatedUser) -> FlowResult<Vec<Shortage>> {
    let reference = format!("TRANSFER-{}", t.id);
    let load_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO loads (load_type, status, warehouse_id, reference_number, expected_delivery, transfer_id, created_by, updated_by)
         VALUES ('SHIPPING', 'SCHEDULED', ?, ?, COALESCE(?, CURRENT_TIMESTAMP), ?, ?, ?) RETURNING id",
    )
    .bind(t.from_warehouse_id)
    .bind(&reference)
    .bind(t.ship_date)
    .bind(t.id)
    .bind(user.user_id)
    .bind(user.user_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    for line in &t.lines {
        query("INSERT INTO load_lines (load_id, sku, qty, created_by, updated_by) VALUES (?, ?, ?, ?, ?)")
            .bind(load_id)
            .bind(&line.sku)
            .bind(line.qty)
            .bind(user.user_id)
            .bind(user.user_id)
            .execute(&mut *conn)
            .await?;
    }
    query("UPDATE transfers SET status = 'PICKING', shipping_load_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'DRAFT'")
        .bind(load_id)
        .bind(user.user_id)
        .bind(t.id)
        .execute(&mut *conn)
        .await?;
    let allocation = crate::picking::allocate_in(&mut *conn, load_id, false, &[], None, user).await?;
    Ok(allocation.shortages)
}

/// PICKING → IN_TRANSIT: the picked stock leaves for the other warehouse.
async fn ship(conn: &mut SqliteConnection, t: &Transfer, user: &AuthenticatedUser) -> FlowResult<()> {
    let load_id = t.shipping_load_id.ok_or_else(|| FlowError::Invalid(format!("Transfer {} has no shipping load", t.id)))?;
    let pending: i64 = query_scalar("SELECT COUNT(*) FROM picks WHERE load_id = ? AND status = 'PENDING' AND active").bind(load_id).fetch_one(&mut *conn).await?;
    if pending > 0 {
        return Err(FlowError::Invalid(format!("Transfer {} still has {pending} picks to make", t.id)));
    }
    let lots: Vec<i64> = query_scalar("SELECT id FROM lots WHERE active AND status = 'PICKED' AND pallet_id IN (SELECT id FROM pallets WHERE load_id = ?)")
        .bind(load_id)
        .fetch_all(&mut *conn)
        .await?;
    if lots.is_empty() {
        return Err(FlowError::Invalid(format!("Nothing has been picked for transfer {}", t.id)));
    }
    crate::quality::service::refuse_held(&mut *conn, &lots, "shipped").await?;

    // Out of the sending warehouse: in transit, on hand nowhere. The lots take their cost here
    // with them (design.md §16.10).
    crate::costing::fix_cost(&mut *conn, &lots).await?;
    let before = ledger::snapshot(&mut *conn, &lots).await?;
    for id in &lots {
        query("UPDATE lots SET status = 'IN_TRANSIT', storage_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(user.user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    let after = ledger::snapshot(&mut *conn, &lots).await?;
    let cause = ledger::Cause::new(ledger::txn_type::TRANSFER_OUT, ledger::ref_type::TRANSFER, t.id, user.user_id)
        .note(format!("To warehouse {}", t.to_warehouse_id));
    ledger::record(&mut *conn, &cause, &before, &after).await?;

    // The receiving side: a load in the other warehouse with the same pallets. The lots become
    // INCOMING there; that changes nothing on hand, so it writes no ledger rows.
    let pallets: Vec<i64> = query_scalar("SELECT DISTINCT pallet_id FROM lots WHERE id IN (SELECT value FROM json_each(?))")
        .bind(serde_json::to_string(&lots).unwrap_or_default())
        .fetch_all(&mut *conn)
        .await?;
    let receiving = query(
        "INSERT INTO loads (load_type, status, warehouse_id, reference_number, expected_delivery, transfer_id, created_by, updated_by)
         VALUES ('RECEIVING', 'IN_TRANSIT', ?, ?, COALESCE(?, datetime('now', '+1 day')), ?, ?, ?)",
    )
    .bind(t.to_warehouse_id)
    .bind(format!("TRANSFER-{}", t.id))
    .bind(t.expected_date)
    .bind(t.id)
    .bind(user.user_id)
    .bind(user.user_id)
    .execute(&mut *conn)
    .await?
    .last_insert_rowid();
    for pallet in &pallets {
        query("UPDATE pallets SET load_id = ?, warehouse_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(receiving)
            .bind(t.to_warehouse_id)
            .bind(user.user_id)
            .bind(pallet)
            .execute(&mut *conn)
            .await?;
    }
    for id in &lots {
        query("UPDATE lots SET status = ?, warehouse_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(lot_status::INCOMING)
            .bind(t.to_warehouse_id)
            .bind(user.user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    query("UPDATE loads SET status = 'COMPLETED', completed_at = CURRENT_TIMESTAMP, actual_delivery = COALESCE(actual_delivery, CURRENT_TIMESTAMP),
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(load_id)
        .execute(&mut *conn)
        .await?;
    query("UPDATE transfers SET status = 'IN_TRANSIT', receiving_load_id = ?, shipped_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(receiving)
        .bind(user.user_id)
        .bind(t.id)
        .execute(&mut *conn)
        .await?;
    crate::tasks::service::sync_pick_tasks(&mut *conn, user.user_id).await?;
    Ok(())
}

/// Cancels a transfer that hasn't shipped. Stock already picked must be put back first.
async fn cancel(conn: &mut SqliteConnection, t: &Transfer, user_id: i64) -> FlowResult<()> {
    if let Some(load_id) = t.shipping_load_id {
        let picked: i64 = query_scalar("SELECT COUNT(*) FROM picks WHERE load_id = ? AND status = 'PICKED' AND active").bind(load_id).fetch_one(&mut *conn).await?;
        if picked > 0 {
            return Err(FlowError::Conflict(format!("Transfer {} has {picked} picks made: put the stock back before cancelling", t.id)));
        }
        query("UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE load_id = ? AND status = 'PENDING'")
            .bind(user_id)
            .bind(load_id)
            .execute(&mut *conn)
            .await?;
        query("UPDATE loads SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(load_id).execute(&mut *conn).await?;
        crate::tasks::service::sync_pick_tasks(&mut *conn, user_id).await?;
    }
    query("UPDATE transfers SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(t.id).execute(&mut *conn).await?;
    Ok(())
}

/// After a pallet of a transfer's receiving load is received: when nothing on the load is still
/// incoming, the transfer is RECEIVED and its overdue exception closes. Returns the transfer id
/// when it was received just now.
pub async fn after_receipt(conn: &mut SqliteConnection, load_id: i64, user_id: i64) -> FlowResult<Option<i64>> {
    let transfer: Option<i64> = query_scalar("SELECT id FROM transfers WHERE receiving_load_id = ? AND status = 'IN_TRANSIT' AND active")
        .bind(load_id)
        .fetch_optional(&mut *conn)
        .await?;
    let Some(id) = transfer else { return Ok(None) };
    let incoming: i64 = query_scalar("SELECT COUNT(*) FROM lots WHERE status = 'INCOMING' AND active AND pallet_id IN (SELECT id FROM pallets WHERE load_id = ?)")
        .bind(load_id)
        .fetch_one(&mut *conn)
        .await?;
    if incoming > 0 {
        return Ok(None);
    }
    query("UPDATE transfers SET status = 'RECEIVED', received_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE code = ? AND ref_id = ? AND status = 'NEW' AND active")
        .bind("Transfer received")
        .bind(user_id)
        .bind(crate::exceptions::ExceptionCode::TransferOverdue as i32)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(Some(id))
}
