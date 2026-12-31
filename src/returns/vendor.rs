//! Return to vendor (agent_docs/design.md §18.3).
//!
//! A vendor return names specific lots (stock rejected at receipt, refurbish-failed, recalled,
//! or returned and sent back) and ships them on a load of its own, like a transfer (§16.5):
//! DRAFT → PICKING (a shipping load `RTV-{id}` with a pick for exactly each named lot, no FEFO
//! and no substitution) → SHIPPED (RTV ledger rows, not SHIP, so cost of goods shipped is
//! unchanged) → CLOSED with the vendor's credit, or CANCELLED before it ships.
//!
//! It is the one path where held stock is picked and shipped. [`allows_held`] is the single
//! check: a load tied to a vendor return, and only the lots named on it.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::ExceptionCode;
use crate::integrations::{self, event};
use crate::inventory::ledger;

use super::{clean, SCHEMA_VERSION};

pub mod status {
    pub const DRAFT: &str = "DRAFT";
    pub const PICKING: &str = "PICKING";
    pub const SHIPPED: &str = "SHIPPED";
    pub const CLOSED: &str = "CLOSED";
    pub const CANCELLED: &str = "CANCELLED";
}

pub const REASONS: [&str; 6] = ["RETURN", "QC_FAILED", "RECALL", "DAMAGE", "EXPIRED", "OTHER"];
/// Hold reasons whose stock may go back to a vendor.
const CANDIDATE_HOLDS: &str = "('RTV_PENDING', 'QC_FAILED', 'DAMAGE', 'RECALL')";

/// Whether held stock may be picked or shipped on this load: only when the load ships a vendor
/// return and every lot is one it names (or the part picked from one). Every outbound path that
/// refuses held stock asks this first.
pub async fn allows_held(conn: &mut SqliteConnection, load_id: i64, lot_ids: &[i64]) -> FlowResult<bool> {
    let rtv: Option<Option<i64>> = query_scalar("SELECT vendor_return_id FROM loads WHERE id = ?").bind(load_id).fetch_optional(&mut *conn).await?;
    let Some(rtv) = rtv.flatten() else { return Ok(false) };
    for lot in lot_ids {
        let named: bool = query_scalar(
            "SELECT EXISTS(SELECT 1 FROM vendor_return_lines v WHERE v.vendor_return_id = ? AND (v.lot_id = ?
                OR v.pick_id IN (SELECT p.id FROM picks p WHERE p.picked_lot_id = ?)))",
        )
        .bind(rtv)
        .bind(lot)
        .bind(lot)
        .fetch_one(&mut *conn)
        .await?;
        if !named {
            return Ok(false);
        }
    }
    Ok(true)
}

/// 409 if any lot is held, unless the load ships a vendor return naming them all.
pub async fn refuse_held_on(conn: &mut SqliteConnection, load_id: i64, lot_ids: &[i64], what: &str) -> FlowResult<()> {
    if allows_held(&mut *conn, load_id, lot_ids).await? {
        return Ok(());
    }
    crate::quality::service::refuse_held(conn, lot_ids, what).await
}

/// The vendor return a load ships, if any.
pub async fn of_load(conn: &mut SqliteConnection, load_id: i64) -> FlowResult<Option<i64>> {
    Ok(query_scalar::<_, Option<i64>>("SELECT vendor_return_id FROM loads WHERE id = ?").bind(load_id).fetch_optional(&mut *conn).await?.flatten())
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorReturn {
    pub id: i64,
    pub warehouse_id: i64,
    /// RTV-00004
    pub rtv_number: String,
    pub vendor_id: i64,
    pub vendor_name: Option<String>,
    /// The vendor's own authorization
    pub vendor_rma_number: Option<String>,
    pub carrier_id: Option<i64>,
    pub carrier_name: Option<String>,
    pub ship_date: Option<DateTime<Utc>>,
    /// DRAFT, PICKING, SHIPPED, CLOSED or CANCELLED
    pub status: String,
    /// The shipping load it is picked onto
    pub load_id: Option<i64>,
    pub shipped_at: Option<DateTime<Utc>>,
    pub closed_at: Option<DateTime<Utc>>,
    /// The credit the vendor gave, entered on close
    pub credit_amount: Option<f64>,
    pub note: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    pub qty: i64,
    /// At the lots' cost
    pub value: f64,
    #[sqlx(skip)]
    pub lines: Vec<VendorReturnLine>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorReturnLine {
    pub id: i64,
    pub lot_id: i64,
    pub lot_code: Option<String>,
    pub sku: String,
    pub item_name: Option<String>,
    pub qty: i64,
    /// RETURN, QC_FAILED, RECALL, DAMAGE, EXPIRED or OTHER
    pub reason: String,
    pub source_ref: Option<String>,
    pub note: Option<String>,
    pub storage_name: Option<String>,
    pub pick_id: Option<i64>,
    /// PENDING, PICKED or CANCELLED
    pub pick_status: Option<String>,
    pub unit_cost: Option<f64>,
    /// The serials shipped, once it left
    #[sqlx(skip)]
    pub serials: Vec<String>,
}

const SELECT: &str = "SELECT v.id, v.warehouse_id, v.rtv_number, v.vendor_id, c.name AS vendor_name, v.vendor_rma_number, v.carrier_id, ca.name AS carrier_name,
        v.ship_date, v.status, v.load_id, v.shipped_at, v.closed_at, v.credit_amount, v.note, v.created_at,
        COALESCE((SELECT SUM(l.qty) FROM vendor_return_lines l WHERE l.vendor_return_id = v.id), 0) AS qty,
        ROUND(COALESCE((SELECT SUM(l.qty * COALESCE(lc.unit_cost, 0)) FROM vendor_return_lines l LEFT JOIN lot_costs_v lc ON lc.lot_id = l.lot_id
                        WHERE l.vendor_return_id = v.id), 0), 2) AS value
    FROM vendor_returns v LEFT JOIN companies c ON c.id = v.vendor_id LEFT JOIN companies ca ON ca.id = v.carrier_id WHERE v.active";

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

async fn with_lines(conn: &mut SqliteConnection, mut v: VendorReturn) -> FlowResult<VendorReturn> {
    let mut lines: Vec<VendorReturnLine> = query_as(
        "SELECT l.id, l.lot_id, lt.scan_code AS lot_code, l.sku, i.name AS item_name, l.qty, l.reason, l.source_ref, l.note, ss.name AS storage_name,
            l.pick_id, p.status AS pick_status, lc.unit_cost
         FROM vendor_return_lines l JOIN lots lt ON lt.id = l.lot_id LEFT JOIN items i ON i.sku = l.sku LEFT JOIN storage_space ss ON ss.id = lt.storage_id
         LEFT JOIN picks p ON p.id = l.pick_id LEFT JOIN lot_costs_v lc ON lc.lot_id = l.lot_id
         WHERE l.vendor_return_id = ? ORDER BY l.id",
    )
    .bind(v.id)
    .fetch_all(&mut *conn)
    .await?;
    for l in lines.iter_mut() {
        let lot = query_scalar::<_, Option<i64>>("SELECT picked_lot_id FROM picks WHERE id = ?").bind(l.pick_id).fetch_optional(&mut *conn).await?.flatten().unwrap_or(l.lot_id);
        l.serials = query_scalar("SELECT serial FROM serials WHERE lot_id = ? AND status = 'RETURNED_TO_VENDOR' ORDER BY serial").bind(lot).fetch_all(&mut *conn).await?;
    }
    v.lines = lines;
    Ok(v)
}

pub async fn find_vendor_return(conn: &mut SqliteConnection, id: i64) -> FlowResult<VendorReturn> {
    let v: Option<VendorReturn> = query_as(sql(format!("{SELECT} AND v.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    with_lines(conn, v.ok_or_else(|| FlowError::NotFound(format!("Vendor return {id}")))?).await
}

pub async fn find_vendor_returns(conn: &mut SqliteConnection, warehouse_id: Option<i64>, status: Option<&str>, vendor_id: Option<i64>) -> FlowResult<Vec<VendorReturn>> {
    let found: Vec<VendorReturn> = query_as(sql(format!(
        "{SELECT} AND (? IS NULL OR v.warehouse_id = ?) AND (? IS NULL OR v.status = ?) AND (? IS NULL OR v.vendor_id = ?) ORDER BY v.id DESC LIMIT 500"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(status)
    .bind(status)
    .bind(vendor_id)
    .bind(vendor_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::with_capacity(found.len());
    for v in found {
        out.push(with_lines(conn, v).await?);
    }
    Ok(out)
}

/// Stock that could go back to a vendor.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RtvCandidate {
    pub lot_id: i64,
    pub lot_code: Option<String>,
    pub sku: String,
    pub item_name: Option<String>,
    pub qty: i64,
    pub storage_name: Option<String>,
    pub pallet_scan_code: Option<String>,
    /// What it is held for: RTV_PENDING, QC_FAILED, DAMAGE or RECALL
    pub hold_reason: String,
    /// The line reason it would take
    pub reason: String,
    /// Who it would go back to: the disposition's vendor, else the item's preferred vendor
    pub vendor_id: Option<i64>,
    pub vendor_name: Option<String>,
    pub unit_cost: Option<f64>,
    pub value: Option<f64>,
    pub source_ref: Option<String>,
    /// On an RTV_PENDING hold since
    pub held_since: DateTime<Utc>,
}

/// Held stock of the warehouse that may go back to `vendor_id` (any vendor when None), not on an
/// open vendor return.
pub async fn candidates(conn: &mut SqliteConnection, warehouse_id: i64, vendor_id: Option<i64>) -> FlowResult<Vec<RtvCandidate>> {
    Ok(query_as(sql(format!(
        "SELECT * FROM (
            SELECT l.id AS lot_id, l.scan_code AS lot_code, l.sku, i.name AS item_name, l.item_qty AS qty, ss.name AS storage_name, p.scan_code AS pallet_scan_code,
                h.reason AS hold_reason,
                CASE h.reason WHEN 'RTV_PENDING' THEN 'RETURN' WHEN 'QC_FAILED' THEN 'QC_FAILED' WHEN 'RECALL' THEN 'RECALL' ELSE 'DAMAGE' END AS reason,
                COALESCE((SELECT d.vendor_id FROM return_dispositions d WHERE d.lot_id = l.id AND d.vendor_id IS NOT NULL ORDER BY d.id DESC LIMIT 1), i.prefered_vendor_id) AS vendor_id,
                lc.unit_cost, ROUND(l.item_qty * lc.unit_cost, 2) AS value,
                CASE WHEN h.reason = 'RECALL' THEN (SELECT 'Recall ' || rc.recall_number FROM inventory_holds rh JOIN recalls rc ON rc.id = rh.recall_id WHERE rh.id = h.hold_id)
                     WHEN l.rma_receipt_id IS NOT NULL THEN (SELECT r.rma_number FROM rma_receipts x JOIN rma_lines rl ON rl.id = x.rma_line_id JOIN rmas r ON r.id = rl.rma_id
                                                             WHERE x.id = l.rma_receipt_id)
                     WHEN h.reason = 'QC_FAILED' THEN (SELECT 'QC inspection ' || q.id FROM qc_inspections q WHERE q.lot_id = l.id ORDER BY q.id DESC LIMIT 1)
                END AS source_ref,
                (SELECT hh.updated_at FROM inventory_holds hh WHERE hh.id = h.hold_id) AS held_since
            FROM lots l
            JOIN (SELECT lot_id, MIN(hold_id) AS hold_id,
                    CASE MIN(CASE reason WHEN 'RECALL' THEN 0 WHEN 'QC_FAILED' THEN 1 WHEN 'RTV_PENDING' THEN 2 ELSE 3 END)
                        WHEN 0 THEN 'RECALL' WHEN 1 THEN 'QC_FAILED' WHEN 2 THEN 'RTV_PENDING' ELSE 'DAMAGE' END AS reason
                  FROM lot_holds_v WHERE reason IN {CANDIDATE_HOLDS} GROUP BY lot_id) h ON h.lot_id = l.id
            LEFT JOIN items i ON i.sku = l.sku LEFT JOIN storage_space ss ON ss.id = l.storage_id LEFT JOIN pallets p ON p.id = l.pallet_id
            LEFT JOIN lot_costs_v lc ON lc.lot_id = l.id
            WHERE l.warehouse_id = ? AND l.active AND l.status IN ('RECEIVED', 'STORED') AND l.item_qty > 0
              AND NOT EXISTS (SELECT 1 FROM vendor_return_lines vl JOIN vendor_returns v ON v.id = vl.vendor_return_id
                              WHERE vl.lot_id = l.id AND v.status IN ('DRAFT', 'PICKING') AND v.active)
         ) c LEFT JOIN (SELECT id AS vid, name AS vendor_name FROM companies) vn ON vn.vid = c.vendor_id
         WHERE (? IS NULL OR c.vendor_id = ? OR c.vendor_id IS NULL) ORDER BY c.held_since, c.lot_id"
    )))
    .bind(warehouse_id)
    .bind(vendor_id)
    .bind(vendor_id)
    .fetch_all(&mut *conn)
    .await?)
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorReturnLineDto {
    pub lot_id: i64,
    /// Base units (the whole lot when left out)
    #[serde(default)]
    pub qty: Option<i64>,
    /// RETURN, QC_FAILED, RECALL, DAMAGE, EXPIRED or OTHER (from the lot's hold when left out)
    #[serde(default)]
    pub reason: Option<String>,
    /// Why stock that isn't held goes back (overstock), required for it
    #[serde(default)]
    pub note: Option<String>,
}

/// A new vendor return (`POST /vendor-returns`).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorReturnDto {
    pub warehouse_id: i64,
    /// A company that is a vendor
    pub vendor_id: i64,
    #[serde(default)]
    pub vendor_rma_number: Option<String>,
    #[serde(default)]
    pub carrier_id: Option<i64>,
    #[serde(default)]
    pub ship_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub note: Option<String>,
    pub lines: Vec<VendorReturnLineDto>,
}

/// Creates a DRAFT vendor return; returns its id. A lot on another open vendor return is 409.
pub async fn create(conn: &mut SqliteConnection, dto: &VendorReturnDto, user_id: i64) -> FlowResult<i64> {
    let is_vendor: Option<bool> = query_scalar("SELECT is_vendor FROM companies WHERE id = ? AND active").bind(dto.vendor_id).fetch_optional(&mut *conn).await?;
    match is_vendor {
        None => return Err(FlowError::NotFound(format!("Company {}", dto.vendor_id))),
        Some(false) => return Err(FlowError::Invalid(format!("Company {} isn't a vendor", dto.vendor_id))),
        Some(true) => {}
    }
    if let Some(c) = dto.carrier_id {
        let ok: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM companies WHERE id = ? AND active AND is_carrier)").bind(c).fetch_one(&mut *conn).await?;
        if !ok {
            return Err(FlowError::Invalid(format!("Company {c} isn't a carrier")));
        }
    }
    if dto.lines.is_empty() {
        return Err(FlowError::Invalid("A vendor return needs at least one lot".to_string()));
    }
    let all = candidates(&mut *conn, dto.warehouse_id, None).await?;
    let mut lines = Vec::new();
    for (i, line) in dto.lines.iter().enumerate() {
        let n = i + 1;
        let lot: Option<(i64, String, String, i64)> = query_as("SELECT COALESCE(warehouse_id, 0), sku, status, item_qty FROM lots WHERE id = ? AND active")
            .bind(line.lot_id)
            .fetch_optional(&mut *conn)
            .await?;
        let (wh, sku, lot_status, lot_qty) = lot.ok_or_else(|| FlowError::NotFound(format!("Lot {}", line.lot_id)))?;
        if wh != dto.warehouse_id {
            return Err(FlowError::Invalid(format!("Line {n}: lot {} is in another warehouse", line.lot_id)));
        }
        if !["RECEIVED", "STORED"].contains(&lot_status.as_str()) {
            return Err(FlowError::Invalid(format!("Line {n}: lot {} is {}", line.lot_id, lot_status.to_lowercase())));
        }
        let open: Option<String> = query_scalar(
            "SELECT v.rtv_number FROM vendor_return_lines vl JOIN vendor_returns v ON v.id = vl.vendor_return_id
             WHERE vl.lot_id = ? AND v.status IN ('DRAFT', 'PICKING') AND v.active LIMIT 1",
        )
        .bind(line.lot_id)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(other) = open {
            return Err(FlowError::Conflict(format!("Lot {} is already on vendor return {other}", line.lot_id)));
        }
        if lines.iter().any(|l: &(i64, String, i64, String, Option<String>, Option<String>)| l.0 == line.lot_id) {
            return Err(FlowError::Invalid(format!("Lot {} is named twice", line.lot_id)));
        }
        let qty = line.qty.unwrap_or(lot_qty);
        let free = lot_qty - crate::moves::service::reserved_qty(&mut *conn, line.lot_id, None).await?;
        if qty <= 0 || qty > free {
            return Err(FlowError::Invalid(format!("Line {n}: lot {} has {} free to send back", line.lot_id, free.max(0))));
        }
        let candidate = all.iter().find(|c| c.lot_id == line.lot_id);
        let note = clean(line.note.as_deref(), 255, "The note")?;
        if candidate.is_none() && note.is_none() {
            return Err(FlowError::Invalid(format!("Line {n}: lot {} isn't held: say why it goes back (overstock) in the note", line.lot_id)));
        }
        let reason = match line.reason.as_deref().map(|r| r.trim().to_uppercase()).filter(|r| !r.is_empty()) {
            Some(r) if REASONS.contains(&r.as_str()) => r,
            Some(r) => return Err(FlowError::Invalid(format!("Line {n}: a reason is one of {}, not {r}", REASONS.join(", ")))),
            None => candidate.map(|c| c.reason.clone()).unwrap_or_else(|| "OTHER".to_string()),
        };
        lines.push((line.lot_id, sku, qty, reason, candidate.and_then(|c| c.source_ref.clone()), note));
    }
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO vendor_returns (warehouse_id, rtv_number, vendor_id, vendor_rma_number, carrier_id, ship_date, status, note, created_by, updated_by)
         VALUES (?, 'RTV-NEW-' || hex(randomblob(8)), ?, ?, ?, ?, 'DRAFT', ?, ?, ?) RETURNING id",
    )
    .bind(dto.warehouse_id)
    .bind(dto.vendor_id)
    .bind(clean(dto.vendor_rma_number.as_deref(), 64, "The vendor's RMA number")?)
    .bind(dto.carrier_id)
    .bind(dto.ship_date)
    .bind(clean(dto.note.as_deref(), 512, "The note")?)
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    query("UPDATE vendor_returns SET rtv_number = printf('RTV-%05d', id) WHERE id = ?").bind(id).execute(&mut *conn).await?;
    for (lot, sku, qty, reason, source, note) in lines {
        query("INSERT INTO vendor_return_lines (vendor_return_id, lot_id, sku, qty, reason, source_ref, note, created_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(id)
            .bind(lot)
            .bind(sku)
            .bind(qty)
            .bind(reason)
            .bind(source)
            .bind(note)
            .bind(user_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(id)
}

/// A status change (`PUT /vendor-returns/{id}/status`): PICKING, SHIPPED, CLOSED or CANCELLED.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorReturnStatusDto {
    pub status: String,
    /// On CLOSED: the credit the vendor gave (the WMS posts nothing for it)
    #[serde(default)]
    pub credit_amount: Option<f64>,
}

/// Moves a vendor return on.
pub async fn change_status(conn: &mut SqliteConnection, id: i64, dto: &VendorReturnStatusDto, user: &AuthenticatedUser) -> FlowResult<VendorReturn> {
    let v = find_vendor_return(&mut *conn, id).await?;
    let to = dto.status.trim().to_uppercase();
    match (v.status.as_str(), to.as_str()) {
        (status::DRAFT, status::PICKING) => start_picking(&mut *conn, &v, user).await?,
        (status::PICKING, status::SHIPPED) => ship(&mut *conn, &v, user).await?,
        (status::SHIPPED, status::CLOSED) => {
            if dto.credit_amount.is_some_and(|c| !(0.0..=1e9).contains(&c)) {
                return Err(FlowError::Invalid("The credit is 0 or more".to_string()));
            }
            query("UPDATE vendor_returns SET status = 'CLOSED', closed_at = CURRENT_TIMESTAMP, credit_amount = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(dto.credit_amount)
                .bind(user.user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
        }
        (status::DRAFT | status::PICKING, status::CANCELLED) => cancel(&mut *conn, &v, user.user_id).await?,
        (from, to) => return Err(FlowError::Invalid(format!("{} is {from}; it can't become {to}", v.rtv_number))),
    }
    find_vendor_return(conn, id).await
}

/// DRAFT → PICKING: a shipping load with a line and a pick for exactly each named lot.
async fn start_picking(conn: &mut SqliteConnection, v: &VendorReturn, user: &AuthenticatedUser) -> FlowResult<()> {
    let address: Option<i64> = query_scalar::<_, Option<i64>>("SELECT address_id FROM companies WHERE id = ?").bind(v.vendor_id).fetch_optional(&mut *conn).await?.flatten();
    let load_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO loads (load_type, status, warehouse_id, reference_number, expected_delivery, vendor_return_id, carrier_company_id, customer_address_id,
            created_by, updated_by)
         VALUES ('SHIPPING', 'SCHEDULED', ?, ?, COALESCE(?, CURRENT_TIMESTAMP), ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(v.warehouse_id)
    .bind(&v.rtv_number)
    .bind(v.ship_date)
    .bind(v.id)
    .bind(v.carrier_id)
    .bind(address)
    .bind(user.user_id)
    .bind(user.user_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    for line in &v.lines {
        let (lot_qty, lot_status): (i64, String) = query_as("SELECT item_qty, status FROM lots WHERE id = ?").bind(line.lot_id).fetch_one(&mut *conn).await?;
        let free = lot_qty - crate::moves::service::reserved_qty(&mut *conn, line.lot_id, None).await?;
        if !["RECEIVED", "STORED"].contains(&lot_status.as_str()) || line.qty > free {
            return Err(FlowError::Conflict(format!("Lot {} no longer has {} free to send back ({free})", line.lot_id, line.qty)));
        }
        let load_line = sqlx::query_scalar::<_, i64>("INSERT INTO load_lines (load_id, sku, qty, created_by, updated_by) VALUES (?, ?, ?, ?, ?) RETURNING id")
            .bind(load_id)
            .bind(&line.sku)
            .bind(line.qty)
            .bind(user.user_id)
            .bind(user.user_id)
            .fetch_one(&mut *conn)
            .await?
            ;
        let pick = sqlx::query_scalar::<_, i64>("INSERT INTO picks (load_id, load_line_id, lot_id, qty, status, created_by, updated_by) VALUES (?, ?, ?, ?, 'PENDING', ?, ?) RETURNING id")
            .bind(load_id)
            .bind(load_line)
            .bind(line.lot_id)
            .bind(line.qty)
            .bind(user.user_id)
            .bind(user.user_id)
            .fetch_one(&mut *conn)
            .await?
            ;
        query("UPDATE vendor_return_lines SET pick_id = ? WHERE id = ?").bind(pick).bind(line.id).execute(&mut *conn).await?;
    }
    query("UPDATE loads SET status = 'PICKING', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user.user_id).bind(load_id).execute(&mut *conn).await?;
    query("UPDATE vendor_returns SET status = 'PICKING', load_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND status = 'DRAFT'")
        .bind(load_id)
        .bind(user.user_id)
        .bind(v.id)
        .execute(&mut *conn)
        .await?;
    crate::tasks::service::sync_pick_tasks(&mut *conn, user.user_id).await?;
    Ok(())
}

/// PICKING → SHIPPED: the picked lots leave for the vendor (RTV rows at their cost), their own
/// holds close ("shipped to vendor"), their serials are RETURNED_TO_VENDOR and the load completes.
async fn ship(conn: &mut SqliteConnection, v: &VendorReturn, user: &AuthenticatedUser) -> FlowResult<()> {
    let load_id = v.load_id.ok_or_else(|| FlowError::Invalid(format!("{} has no load", v.rtv_number)))?;
    let pending: i64 = query_scalar("SELECT COUNT(*) FROM picks WHERE load_id = ? AND status = 'PENDING' AND active").bind(load_id).fetch_one(&mut *conn).await?;
    if pending > 0 {
        return Err(FlowError::Invalid(format!("{} still has {pending} picks to make", v.rtv_number)));
    }
    let lots: Vec<i64> = query_scalar("SELECT id FROM lots WHERE active AND status = 'PICKED' AND pallet_id IN (SELECT id FROM pallets WHERE load_id = ?) ORDER BY id")
        .bind(load_id)
        .fetch_all(&mut *conn)
        .await?;
    if lots.is_empty() {
        return Err(FlowError::Invalid(format!("Nothing has been picked for {}", v.rtv_number)));
    }
    refuse_held_on(&mut *conn, load_id, &lots, "shipped").await?;
    crate::packing::service::load_cartons(&mut *conn, load_id, user.user_id).await?;

    // Holds: a lot's own close; one that covers other stock too only gets a RELEASE row here.
    let note = format!("Shipped to vendor ({})", v.rtv_number);
    for lot in &lots {
        let holds: Vec<(i64, String)> = query_as("SELECT DISTINCT v.hold_id, h.scope_type FROM lot_holds_v v JOIN inventory_holds h ON h.id = v.hold_id WHERE v.lot_id = ?")
            .bind(lot)
            .fetch_all(&mut *conn)
            .await?;
        for (hold, scope) in holds {
            if scope == crate::quality::service::scope::LOT {
                crate::quality::service::release_in(&mut *conn, hold, Some(&note), user.user_id).await?;
            } else {
                let reason: String = query_scalar("SELECT reason FROM inventory_holds WHERE id = ?").bind(hold).fetch_one(&mut *conn).await?;
                let snap = ledger::snapshot(&mut *conn, &[*lot]).await?;
                let cause = ledger::Cause::new(ledger::txn_type::RELEASE, ledger::ref_type::HOLD, hold, user.user_id).reason(&reason).note(note.clone());
                ledger::mark(&mut *conn, &cause, &snap).await?;
            }
        }
    }

    crate::costing::fix_cost(&mut *conn, &lots).await?;
    let before = ledger::snapshot(&mut *conn, &lots).await?;
    for id in &lots {
        query("UPDATE lots SET status = 'SHIPPED', storage_id = NULL, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(user.user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    let after = ledger::snapshot(&mut *conn, &lots).await?;
    let cause = ledger::Cause::new(ledger::txn_type::RTV, ledger::ref_type::VENDOR_RETURN, v.id, user.user_id)
        .note(format!("{} to {}", v.rtv_number, v.vendor_name.clone().unwrap_or_default()));
    ledger::record(&mut *conn, &cause, &before, &after).await?;

    let serials: Vec<(i64, Option<i64>)> = query_as("SELECT id, lot_id FROM serials WHERE status = 'PICKED' AND lot_id IN (SELECT value FROM json_each(?))")
        .bind(super::ids_json(&lots))
        .fetch_all(&mut *conn)
        .await?;
    for (id, lot) in serials {
        query("UPDATE serials SET status = 'RETURNED_TO_VENDOR', shipped_at = CURRENT_TIMESTAMP, load_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(load_id)
            .bind(user.user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        crate::serials::service::record_event(&mut *conn, id, "RETURNED_TO_VENDOR", lot, (ledger::ref_type::VENDOR_RETURN, v.id), user.user_id).await?;
    }
    query("UPDATE loads SET status = 'COMPLETED', completed_at = CURRENT_TIMESTAMP, actual_delivery = COALESCE(actual_delivery, CURRENT_TIMESTAMP),
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(load_id)
        .execute(&mut *conn)
        .await?;
    crate::appointments::service::on_load_status(&mut *conn, load_id, "COMPLETED", user.user_id).await?;
    crate::yard::service::on_load_status(&mut *conn, load_id, user.user_id).await?;
    query("UPDATE vendor_returns SET status = 'SHIPPED', shipped_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(v.id)
        .execute(&mut *conn)
        .await?;
    for line in &v.lines {
        super::disposition::close_exception(&mut *conn, ExceptionCode::RtvPendingStale, line.lot_id, &format!("Shipped on {}", v.rtv_number), user.user_id).await?;
    }
    crate::tasks::service::sync_pick_tasks(&mut *conn, user.user_id).await?;
    Ok(())
}

/// Cancels a vendor return that hasn't shipped: pending picks are cancelled (stock already
/// picked must be put back first). The holds stay.
async fn cancel(conn: &mut SqliteConnection, v: &VendorReturn, user_id: i64) -> FlowResult<()> {
    if let Some(load_id) = v.load_id {
        let picked: i64 = query_scalar("SELECT COUNT(*) FROM picks WHERE load_id = ? AND status = 'PICKED' AND active").bind(load_id).fetch_one(&mut *conn).await?;
        if picked > 0 {
            return Err(FlowError::Conflict(format!("{} has {picked} picks made: put the stock back before cancelling", v.rtv_number)));
        }
        query("UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE load_id = ? AND status = 'PENDING'")
            .bind(user_id)
            .bind(load_id)
            .execute(&mut *conn)
            .await?;
        query("UPDATE loads SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(load_id).execute(&mut *conn).await?;
        crate::tasks::service::sync_pick_tasks(&mut *conn, user_id).await?;
    }
    query("UPDATE vendor_returns SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(v.id).execute(&mut *conn).await?;
    Ok(())
}

/// Sends `vendor_return.shipped`.
pub fn emit_shipped(app: &AppState, v: &VendorReturn) {
    integrations::emit(
        app,
        event::VENDOR_RETURN_SHIPPED,
        serde_json::json!({
            "schemaVersion": SCHEMA_VERSION, "vendorReturnId": v.id, "rtvNumber": v.rtv_number, "warehouseId": v.warehouse_id, "vendorId": v.vendor_id,
            "vendorName": v.vendor_name, "vendorRmaNumber": v.vendor_rma_number, "loadId": v.load_id, "shippedAt": v.shipped_at, "value": v.value,
            "lines": v.lines.iter().map(|l| serde_json::json!({
                "lotId": l.lot_id, "lotCode": l.lot_code, "sku": l.sku, "qty": l.qty, "reason": l.reason, "sourceRef": l.source_ref,
                "unitCost": l.unit_cost, "serials": l.serials,
            })).collect::<Vec<_>>(),
        }),
    );
}

/// The packing list of a vendor return: what goes back, by lot, with the vendor's RMA number.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorPackingList {
    pub vendor_return: VendorReturn,
    pub ship_from: Option<crate::reports::ManifestAddress>,
    pub ship_to: Option<crate::reports::ManifestAddress>,
}

pub async fn packing_list(conn: &mut SqliteConnection, id: i64) -> FlowResult<VendorPackingList> {
    let v = find_vendor_return(&mut *conn, id).await?;
    let address = |table: &str| {
        format!(
            "SELECT {table}.name AS name, a.street1, a.street2, a.city, a.state, a.postal_code, a.country, a.contact_name, a.contact_phone
             FROM {table} LEFT JOIN addresses a ON a.id = {table}.address_id WHERE {table}.id = ?"
        )
    };
    let ship_to: Option<crate::reports::ManifestAddress> = query_as(sql(address("companies"))).bind(v.vendor_id).fetch_optional(&mut *conn).await?;
    let ship_from: Option<crate::reports::ManifestAddress> = query_as(sql(address("warehouses"))).bind(v.warehouse_id).fetch_optional(&mut *conn).await?;
    Ok(VendorPackingList { vendor_return: v, ship_from, ship_to })
}

/// A row of the vendor returns report (`GET /reports/vendor-returns`).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorReturnsReportRow {
    pub vendor_id: i64,
    pub vendor_name: Option<String>,
    pub reason: String,
    pub returns: i64,
    pub units: i64,
    /// What was sent, at its cost (the RTV rows)
    pub value_shipped: f64,
    /// Credits confirmed on the closed returns
    pub credit_received: f64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VendorReturnsReport {
    pub rows: Vec<VendorReturnsReportRow>,
    /// Stock waiting on an RTV_PENDING hold, not yet on a vendor return
    pub waiting_units: i64,
    pub waiting_value: f64,
}

/// Vendor returns shipped in `[from, to]`, by vendor and reason, and stock waiting for one.
pub async fn report(conn: &mut SqliteConnection, warehouse_id: i64, from: &str, to: &str) -> FlowResult<VendorReturnsReport> {
    let rows: Vec<VendorReturnsReportRow> = query_as(
        "SELECT v.vendor_id, c.name AS vendor_name, l.reason, COUNT(DISTINCT v.id) AS returns, CAST(SUM(l.qty) AS INTEGER) AS units,
            ROUND(-COALESCE(SUM((SELECT SUM(t.extended_cost) FROM inventory_transactions t WHERE t.txn_type = 'RTV' AND t.ref_id = v.id
                AND t.lot_id = COALESCE((SELECT p.picked_lot_id FROM picks p WHERE p.id = l.pick_id), l.lot_id))), 0), 2) AS value_shipped,
            ROUND(COALESCE((SELECT SUM(v2.credit_amount) FROM vendor_returns v2 WHERE v2.vendor_id = v.vendor_id AND v2.status = 'CLOSED'
                AND (? = 0 OR v2.warehouse_id = ?) AND date(v2.shipped_at) BETWEEN date(?) AND date(?)
                AND EXISTS (SELECT 1 FROM vendor_return_lines l2 WHERE l2.vendor_return_id = v2.id AND l2.reason = l.reason)), 0), 2) AS credit_received
         FROM vendor_returns v JOIN vendor_return_lines l ON l.vendor_return_id = v.id LEFT JOIN companies c ON c.id = v.vendor_id
         WHERE v.status IN ('SHIPPED', 'CLOSED') AND v.active AND (? = 0 OR v.warehouse_id = ?) AND date(v.shipped_at) BETWEEN date(?) AND date(?)
         GROUP BY v.vendor_id, l.reason ORDER BY c.name, l.reason",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(from)
    .bind(to)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(from)
    .bind(to)
    .fetch_all(&mut *conn)
    .await?;
    let (waiting_units, waiting_value): (i64, f64) = query_as(
        "SELECT CAST(COALESCE(SUM(l.item_qty), 0) AS INTEGER), ROUND(COALESCE(SUM(l.item_qty * lc.unit_cost), 0), 2)
         FROM lots l LEFT JOIN lot_costs_v lc ON lc.lot_id = l.id
         WHERE l.active AND l.status IN ('RECEIVED', 'STORED') AND (? = 0 OR l.warehouse_id = ?)
           AND EXISTS (SELECT 1 FROM lot_holds_v h WHERE h.lot_id = l.id AND h.reason = 'RTV_PENDING')
           AND NOT EXISTS (SELECT 1 FROM vendor_return_lines vl JOIN vendor_returns v ON v.id = vl.vendor_return_id WHERE vl.lot_id = l.id AND v.status IN ('DRAFT', 'PICKING'))",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(VendorReturnsReport { rows, waiting_units, waiting_value })
}
