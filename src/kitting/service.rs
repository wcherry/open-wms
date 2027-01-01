//! Kitting and light assembly (agent_docs/design.md §16.9).
//!
//! A kit SKU has a versioned bill of materials. A kit work order builds (or breaks) kits at an
//! assembly location: releasing it makes MOVE tasks (ref KIT_WORK_ORDER) that bring the
//! components (or the kits) there; when they are all done it is BUILDING; completing it consumes
//! what is there and makes the new lot (KIT_BUILD / KIT_BREAK ledger rows).

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::inventory::ledger;
use crate::loads::lot_status;
use crate::moves::service::{self as moves, task_kind, MoveTaskDto};

pub mod status {
    pub const PLANNED: &str = "PLANNED";
    pub const PICKING: &str = "PICKING";
    pub const BUILDING: &str = "BUILDING";
    pub const DONE: &str = "DONE";
    pub const CANCELLED: &str = "CANCELLED";
}

pub const BUILD: &str = "BUILD";
pub const BREAK: &str = "BREAK";

// ------------------------------------------------------------------------------ BOMs

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BomLine {
    pub component_sku: String,
    /// Base units in one kit
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Bom {
    pub id: i64,
    pub kit_sku: String,
    pub effective_from: chrono::DateTime<chrono::Utc>,
    pub lines: Vec<BomLine>,
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BomDto {
    pub lines: Vec<BomLine>,
}

async fn bom_lines(conn: &mut SqliteConnection, bom_id: i64) -> FlowResult<Vec<BomLine>> {
    Ok(query_as("SELECT component_sku, qty FROM kit_bom_lines WHERE bom_id = ? ORDER BY id").bind(bom_id).fetch_all(&mut *conn).await?)
}

/// The BOM in effect now for a kit.
pub async fn current_bom(conn: &mut SqliteConnection, kit_sku: &str) -> FlowResult<Bom> {
    let (id, effective_from): (i64, chrono::NaiveDateTime) = query_as(
        "SELECT id, effective_from FROM kit_boms WHERE kit_sku = ? AND active AND datetime(effective_from) <= datetime('now')
         ORDER BY datetime(effective_from) DESC, id DESC LIMIT 1",
    )
    .bind(kit_sku.trim())
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| FlowError::NotFound(format!("A bill of materials for {}", kit_sku.trim())))?;
    Ok(Bom { id, kit_sku: kit_sku.trim().to_string(), effective_from: effective_from.and_utc(), lines: bom_lines(&mut *conn, id).await? })
}

async fn item_exists(conn: &mut SqliteConnection, sku: &str) -> FlowResult<bool> {
    Ok(query_scalar::<_, i64>("SELECT id FROM items WHERE sku = ? AND active").bind(sku).fetch_optional(&mut *conn).await?.is_some())
}

/// Saves a new version of a kit's BOM, in effect from now.
pub async fn save_bom(conn: &mut SqliteConnection, kit_sku: &str, dto: &BomDto, user_id: i64) -> FlowResult<Bom> {
    let kit = kit_sku.trim();
    if !item_exists(&mut *conn, kit).await? {
        return Err(FlowError::Invalid(format!("No item {kit}")));
    }
    if dto.lines.is_empty() || dto.lines.len() > 50 {
        return Err(FlowError::Invalid("A bill of materials has 1 to 50 lines".to_string()));
    }
    let mut seen = Vec::new();
    for line in &dto.lines {
        let sku = line.component_sku.trim();
        if sku == kit {
            return Err(FlowError::Invalid("A kit can't contain itself".to_string()));
        }
        if seen.contains(&sku) {
            return Err(FlowError::Invalid(format!("{sku} is on two lines")));
        }
        if line.qty <= 0 {
            return Err(FlowError::Invalid(format!("{sku}: the quantity per kit must be above 0")));
        }
        if !item_exists(&mut *conn, sku).await? {
            return Err(FlowError::Invalid(format!("No item {sku}")));
        }
        seen.push(sku);
    }
    let id = sqlx::query_scalar::<_, i64>("INSERT INTO kit_boms (kit_sku, created_by) VALUES (?, ?) RETURNING id").bind(kit).bind(user_id).fetch_one(&mut *conn).await?;
    for line in &dto.lines {
        query("INSERT INTO kit_bom_lines (bom_id, component_sku, qty) VALUES (?, ?, ?)")
            .bind(id)
            .bind(line.component_sku.trim())
            .bind(line.qty)
            .execute(&mut *conn)
            .await?;
    }
    current_bom(&mut *conn, kit).await
}

// ------------------------------------------------------------------------------ work orders

/// What a work order needs at its assembly location, and what is there.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkOrderLine {
    pub sku: String,
    pub needed: i64,
    /// Stored at the assembly location now
    pub at_assembly: i64,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KitWorkOrder {
    pub id: i64,
    pub warehouse_id: i64,
    /// BUILD or BREAK
    pub direction: String,
    pub kit_sku: String,
    pub bom_id: i64,
    pub qty: i64,
    /// PLANNED, PICKING, BUILDING, DONE or CANCELLED
    pub status: String,
    pub assembly_storage_id: i64,
    pub assembly_name: String,
    pub assembly_scan_code: String,
    pub source_lot_id: Option<i64>,
    pub result_lot_id: Option<i64>,
    pub due_at: Option<chrono::DateTime<chrono::Utc>>,
    pub note: Option<String>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub finished_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Its MOVE tasks not yet done
    pub tasks_open: i64,
    pub tasks_done: i64,
    #[sqlx(skip)]
    pub lines: Vec<WorkOrderLine>,
}

const WO_SELECT: &str = "SELECT w.id, w.warehouse_id, w.direction, w.kit_sku, w.bom_id, w.qty, w.status, w.assembly_storage_id,
        ss.name AS assembly_name, ss.scan_code AS assembly_scan_code, w.source_lot_id, w.result_lot_id, w.due_at, w.note, w.created_at, w.finished_at,
        (SELECT COUNT(*) FROM work_tasks t WHERE t.ref_type = 'KIT_WORK_ORDER' AND t.ref_id = w.id AND t.active AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')) AS tasks_open,
        (SELECT COUNT(*) FROM work_tasks t WHERE t.ref_type = 'KIT_WORK_ORDER' AND t.ref_id = w.id AND t.active AND t.status = 'DONE') AS tasks_done
    FROM kit_work_orders w JOIN storage_space ss ON ss.id = w.assembly_storage_id";

/// Stored, unheld units of `sku` at a location.
/// The unheld stock of `sku` at the location that is free for work order `wo_id`: what picks,
/// moves and other kit work orders take isn't counted, its own reservation is (KI-86).
async fn at_location(conn: &mut SqliteConnection, storage_id: i64, sku: &str, wo_id: i64) -> FlowResult<i64> {
    let lots: Vec<(i64, i64)> = query_as(
        "SELECT l.id, l.item_qty FROM lots l WHERE l.storage_id = ? AND l.sku = ? AND l.status = 'STORED' AND l.active
           AND NOT EXISTS (SELECT 1 FROM lot_holds_v h WHERE h.lot_id = l.id)",
    )
    .bind(storage_id)
    .bind(sku)
    .fetch_all(&mut *conn)
    .await?;
    let mut free = 0;
    for (id, qty) in lots {
        free += (qty - moves::reserved_qty_except(&mut *conn, id, None, Some(wo_id)).await?).max(0);
    }
    Ok(free)
}

/// What the order consumes: the components (BUILD) or the kits (BREAK), with quantities.
async fn needs(conn: &mut SqliteConnection, wo: &KitWorkOrder) -> FlowResult<Vec<(String, i64)>> {
    if wo.direction == BREAK {
        return Ok(vec![(wo.kit_sku.clone(), wo.qty)]);
    }
    Ok(bom_lines(&mut *conn, wo.bom_id).await?.into_iter().map(|l| (l.component_sku, l.qty * wo.qty)).collect())
}

pub async fn find(conn: &mut SqliteConnection, id: i64) -> FlowResult<KitWorkOrder> {
    let mut wo: KitWorkOrder = query_as(sqlx::AssertSqlSafe(format!("{WO_SELECT} WHERE w.id = ? AND w.active")))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Kit work order {id}")))?;
    let mut lines = Vec::new();
    for (sku, needed) in needs(&mut *conn, &wo).await? {
        let at_assembly = at_location(&mut *conn, wo.assembly_storage_id, &sku, wo.id).await?;
        lines.push(WorkOrderLine { sku, needed, at_assembly });
    }
    wo.lines = lines;
    Ok(wo)
}

pub async fn find_all(conn: &mut SqliteConnection, warehouse_id: Option<i64>, statuses: &[String]) -> FlowResult<Vec<KitWorkOrder>> {
    let ids: Vec<i64> = query_scalar(
        "SELECT id FROM kit_work_orders WHERE active AND (? IS NULL OR warehouse_id = ?)
           AND (? = '' OR instr(?, ',' || status || ',') > 0) ORDER BY status IN ('DONE', 'CANCELLED'), due_at IS NULL, due_at, id DESC LIMIT 200",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(statuses.join(","))
    .bind(format!(",{},", statuses.join(",")))
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::new();
    for id in ids {
        out.push(find(&mut *conn, id).await?);
    }
    Ok(out)
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KitWorkOrderDto {
    pub warehouse_id: i64,
    /// BUILD (default) or BREAK
    pub direction: Option<String>,
    pub kit_sku: String,
    pub qty: i64,
    pub assembly_storage_id: i64,
    /// BREAK: the kit lot to break
    pub lot_id: Option<i64>,
    pub due_at: Option<chrono::NaiveDateTime>,
    pub note: Option<String>,
}

pub async fn create(conn: &mut SqliteConnection, dto: &KitWorkOrderDto, user_id: i64) -> FlowResult<i64> {
    let direction = dto.direction.as_deref().unwrap_or(BUILD).trim().to_ascii_uppercase();
    if direction != BUILD && direction != BREAK {
        return Err(FlowError::Invalid("direction is BUILD or BREAK".to_string()));
    }
    if dto.qty <= 0 {
        return Err(FlowError::Invalid("Build or break at least 1 kit".to_string()));
    }
    let bom = current_bom(&mut *conn, &dto.kit_sku).await?;
    let loc = moves::location(&mut *conn, dto.assembly_storage_id, None).await?;
    if loc.warehouse_id != dto.warehouse_id {
        return Err(FlowError::Invalid(format!("{} is in another warehouse", loc.name)));
    }
    if matches!(loc.space_type.as_deref(), Some("QUARANTINE") | Some("CROSS_DOCK")) {
        return Err(FlowError::Invalid(format!("{} can't be an assembly location", loc.name)));
    }
    let mut source = None;
    if direction == BREAK {
        let lot_id = dto.lot_id.ok_or_else(|| FlowError::Invalid("Give the kit lot to break (lotId)".to_string()))?;
        let (sku, qty, st, wh): (String, i64, String, Option<i64>) = query_as("SELECT sku, item_qty, status, warehouse_id FROM lots WHERE id = ? AND active")
            .bind(lot_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or_else(|| FlowError::NotFound(format!("Lot {lot_id}")))?;
        if sku != bom.kit_sku || st != lot_status::STORED || wh != Some(dto.warehouse_id) {
            return Err(FlowError::Invalid(format!("Lot {lot_id} isn't stored {} in this warehouse", bom.kit_sku)));
        }
        if dto.qty > qty {
            return Err(FlowError::Invalid(format!("Lot {lot_id} has {qty} kits")));
        }
        source = Some(lot_id);
    }
    Ok(sqlx::query_scalar::<_, i64>(
        "INSERT INTO kit_work_orders (warehouse_id, direction, kit_sku, bom_id, qty, assembly_storage_id, source_lot_id, due_at, note, created_by, updated_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(dto.warehouse_id)
    .bind(&direction)
    .bind(&bom.kit_sku)
    .bind(bom.id)
    .bind(dto.qty)
    .bind(dto.assembly_storage_id)
    .bind(source)
    .bind(dto.due_at)
    .bind(dto.note.as_deref().map(str::trim).filter(|n| !n.is_empty()))
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    )
}

async fn set_status(conn: &mut SqliteConnection, id: i64, status: &str, user_id: i64) -> FlowResult<()> {
    query(
        "UPDATE kit_work_orders SET status = ?, finished_at = CASE WHEN ? IN ('DONE', 'CANCELLED') THEN CURRENT_TIMESTAMP END,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(status)
    .bind(status)
    .bind(user_id)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Release: MOVE tasks bring what is missing to the assembly location, first to expire first
/// (holds respected). A shortage is a 409 and nothing is created. With everything already
/// there, the order goes straight to BUILDING.
async fn release(conn: &mut SqliteConnection, wo: &KitWorkOrder, user_id: i64) -> FlowResult<()> {
    let mut tasks = 0;
    let mut short = Vec::new();
    for (sku, needed) in needs(&mut *conn, wo).await? {
        let mut missing = needed - at_location(&mut *conn, wo.assembly_storage_id, &sku, wo.id).await?;
        if missing <= 0 {
            continue;
        }
        let candidates: Vec<(i64, i64)> = query_as(
            "SELECT l.id, l.item_qty FROM lots l WHERE l.warehouse_id = ? AND l.sku = ? AND l.status = 'STORED' AND l.active AND l.item_qty > 0
               AND l.storage_id IS NOT ? AND (? IS NULL OR l.id = ?)
               AND NOT EXISTS (SELECT 1 FROM lot_holds_v h WHERE h.lot_id = l.id)
               AND (l.item_best_by_date IS NULL OR datetime(l.item_best_by_date) > datetime('now'))
             ORDER BY l.item_best_by_date IS NULL, datetime(l.item_best_by_date), l.id",
        )
        .bind(wo.warehouse_id)
        .bind(&sku)
        .bind(wo.assembly_storage_id)
        .bind(wo.source_lot_id)
        .bind(wo.source_lot_id)
        .fetch_all(&mut *conn)
        .await?;
        for (lot, qty) in candidates {
            let free = qty - moves::reserved_qty(&mut *conn, lot, None).await?;
            let take = free.min(missing);
            if take <= 0 {
                continue;
            }
            let dto = MoveTaskDto {
                lot_id: Some(lot),
                qty: Some(take),
                to_storage_id: Some(wo.assembly_storage_id),
                priority: Some(2),
                note: Some(format!("Kit work order {} ({} {})", wo.id, wo.qty, wo.kit_sku)),
                ..Default::default()
            };
            moves::create_task(&mut *conn, task_kind::MOVE, &dto, (Some(ledger::ref_type::KIT_WORK_ORDER), Some(wo.id)), user_id).await?;
            tasks += 1;
            missing -= take;
            if missing == 0 {
                break;
            }
        }
        if missing > 0 {
            short.push(format!("{missing} {sku}"));
        }
    }
    if !short.is_empty() {
        return Err(FlowError::Conflict(format!("Not enough free stock for kit work order {}: short {}", wo.id, short.join(", "))));
    }
    set_status(&mut *conn, wo.id, if tasks == 0 { status::BUILDING } else { status::PICKING }, user_id).await
}

/// A MOVE task of a work order is done: with none left, the order is BUILDING.
pub async fn after_task(conn: &mut SqliteConnection, wo_id: i64, user_id: i64) -> FlowResult<()> {
    let wo = find(&mut *conn, wo_id).await?;
    if wo.status == status::PICKING && wo.tasks_open == 0 {
        set_status(&mut *conn, wo_id, status::BUILDING, user_id).await?;
    }
    Ok(())
}

/// Lots at the assembly location to consume, first to expire first: (id, qty to take).
async fn consume_from(conn: &mut SqliteConnection, wo: &KitWorkOrder, sku: &str, needed: i64) -> FlowResult<Vec<(i64, i64)>> {
    let lots: Vec<(i64, i64)> = query_as(
        "SELECT l.id, l.item_qty FROM lots l WHERE l.storage_id = ? AND l.sku = ? AND l.status = 'STORED' AND l.active AND l.item_qty > 0
           AND (? IS NULL OR l.id = ? OR ? = 'BUILD')
         ORDER BY l.item_best_by_date IS NULL, datetime(l.item_best_by_date), l.id",
    )
    .bind(wo.assembly_storage_id)
    .bind(sku)
    .bind(wo.source_lot_id)
    .bind(wo.source_lot_id)
    .bind(&wo.direction)
    .fetch_all(&mut *conn)
    .await?;
    crate::quality::service::refuse_held(&mut *conn, &lots.iter().map(|l| l.0).collect::<Vec<_>>(), "used in a kit").await?;
    let mut left = needed;
    let mut takes = Vec::new();
    for (id, qty) in lots {
        let free = qty - moves::reserved_qty_except(&mut *conn, id, None, Some(wo.id)).await?;
        let take = free.min(left);
        if take > 0 {
            takes.push((id, take));
            left -= take;
        }
        if left == 0 {
            break;
        }
    }
    if left > 0 {
        return Err(FlowError::Conflict(format!("Only {} of the {needed} {sku} are free at {}", needed - left, wo.assembly_name)));
    }
    Ok(takes)
}

/// Completes a BUILDING order: consumes what it needs at the assembly location and makes the
/// new lot(s) there, on a new pallet. A kit's best-by is its earliest component's; broken
/// components take the kit's.
async fn complete(conn: &mut SqliteConnection, wo: &KitWorkOrder, user: &AuthenticatedUser) -> FlowResult<()> {
    let mut takes = Vec::new();
    for (sku, needed) in needs(&mut *conn, wo).await? {
        takes.extend(consume_from(&mut *conn, wo, &sku, needed).await?);
    }
    let consumed: Vec<i64> = takes.iter().map(|t| t.0).collect();
    let best_by: Option<chrono::NaiveDateTime> = query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT MIN(item_best_by_date) FROM lots WHERE id IN ({})",
        consumed.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")
    )))
    .fetch_one(&mut *conn)
    .await?;
    // A kit costs what its components cost (design.md §16.10); unknown when any of them is.
    let mut kit_cost = Some(0.0);
    for (id, take) in &takes {
        let (cost, _) = crate::costing::lot_cost(&mut *conn, *id).await?;
        kit_cost = kit_cost.zip(cost).map(|(sum, c)| sum + c * *take as f64);
    }
    let kit_cost = if wo.direction == BUILD { kit_cost.map(|total| total / wo.qty as f64) } else { None };
    let before = ledger::snapshot(&mut *conn, &consumed).await?;
    for (id, take) in &takes {
        query("UPDATE lots SET item_qty = item_qty - ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(take)
            .bind(user.user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    let made: Vec<(String, i64)> = if wo.direction == BUILD {
        vec![(wo.kit_sku.clone(), wo.qty)]
    } else {
        bom_lines(&mut *conn, wo.bom_id).await?.into_iter().map(|l| (l.component_sku, l.qty * wo.qty)).collect()
    };
    let (pallet, _) = moves::new_pallet(&mut *conn, wo.warehouse_id, if wo.direction == BUILD { "KIT" } else { "BRK" }, user).await?;
    let mut new_lots = Vec::new();
    for (sku, qty) in made {
        new_lots.push(
            query(
                "INSERT INTO lots (status, warehouse_id, sku, item_best_by_date, item_qty, scan_code, pallet_id, storage_id, created_by, updated_by, unit_cost)
                 VALUES ('STORED', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(wo.warehouse_id)
            .bind(&sku)
            .bind(best_by)
            .bind(qty)
            .bind(format!("WO{}", wo.id))
            .bind(pallet)
            .bind(wo.assembly_storage_id)
            .bind(user.user_id)
            .bind(user.user_id)
            .bind(kit_cost)
            .execute(&mut *conn)
            .await?
            .last_insert_rowid(),
        );
    }
    let mut all = consumed.clone();
    all.extend(&new_lots);
    let after = ledger::snapshot(&mut *conn, &all).await?;
    let txn = if wo.direction == BUILD { ledger::txn_type::KIT_BUILD } else { ledger::txn_type::KIT_BREAK };
    let cause = ledger::Cause::new(txn, ledger::ref_type::KIT_WORK_ORDER, wo.id, user.user_id).note(format!("{} {} {}", wo.direction.to_lowercase(), wo.qty, wo.kit_sku));
    ledger::record(&mut *conn, &cause, &before, &after).await?;
    query("UPDATE kit_work_orders SET result_lot_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(if wo.direction == BUILD { new_lots.first().copied() } else { None })
        .bind(user.user_id)
        .bind(wo.id)
        .execute(&mut *conn)
        .await?;
    set_status(&mut *conn, wo.id, status::DONE, user.user_id).await
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KitStatusDto {
    /// PICKING (release), DONE (complete) or CANCELLED
    pub status: String,
    /// DONE: the assembly location scanned, checked when given
    pub assembly_scan_code: Option<String>,
}

pub async fn change_status(conn: &mut SqliteConnection, id: i64, dto: &KitStatusDto, user: &AuthenticatedUser) -> FlowResult<KitWorkOrder> {
    let wo = find(&mut *conn, id).await?;
    let to = dto.status.trim().to_ascii_uppercase();
    match (wo.status.as_str(), to.as_str()) {
        (status::PLANNED, status::PICKING) => release(&mut *conn, &wo, user.user_id).await?,
        (status::BUILDING, status::DONE) => {
            if let Some(scan) = dto.assembly_scan_code.as_deref().map(str::trim).filter(|s| !s.is_empty())
                && !scan.eq_ignore_ascii_case(&wo.assembly_scan_code)
            {
                return Err(FlowError::Invalid(format!("Build it at {} ({}), not {scan}", wo.assembly_name, wo.assembly_scan_code)));
            }
            complete(&mut *conn, &wo, user).await?
        }
        (status::PICKING, status::DONE) => {
            return Err(FlowError::Invalid(format!("Kit work order {id} still has {} moves to make", wo.tasks_open)));
        }
        (status::PLANNED | status::PICKING | status::BUILDING, status::CANCELLED) => {
            query(
                "UPDATE work_tasks SET status = 'CANCELLED', finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
                 WHERE ref_type = 'KIT_WORK_ORDER' AND ref_id = ? AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')",
            )
            .bind(user.user_id)
            .bind(id)
            .execute(&mut *conn)
            .await?;
            set_status(&mut *conn, id, status::CANCELLED, user.user_id).await?
        }
        (from, to) => return Err(FlowError::Invalid(format!("Kit work order {id} is {from}; it can't become {to}"))),
    }
    find(&mut *conn, id).await
}
