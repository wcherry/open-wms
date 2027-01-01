//! Pick faces and their replenishment from reserve (agent_docs/design.md §16.6).
//!
//! A location is a pick face when it has an active `pick_faces` row (decision D1: roles are
//! derived). Below `min_qty` a REPLENISH task (`moves::service`, kind REPLENISH, ref PICK_FACE)
//! moves stock up toward `max_qty` from reserve: STORED, free, unheld stock of the SKU in a
//! location that is not a pick face, quarantine or cross-dock lane, first to expire first.

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{FlowError, FlowResult};
use crate::moves::service::{self as moves, task_kind, MoveTaskDto};

/// What a REPLENISH task refers to.
pub const REF_PICK_FACE: &str = "PICK_FACE";

/// Priorities of REPLENISH tasks: urgent (a pick is short) or routine (below min).
pub const URGENT: i64 = 1;
pub const ROUTINE: i64 = 2;

/// A pick face with its fill level.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PickFace {
    pub id: i64,
    pub warehouse_id: i64,
    pub storage_id: i64,
    pub storage_name: String,
    pub storage_scan_code: String,
    pub sku: String,
    pub item_name: Option<String>,
    /// Base units
    pub min_qty: i64,
    pub max_qty: i64,
    /// Replenished in whole units of this (e.g. CASE); empty = base units
    pub replenish_uom: Option<String>,
    pub active: bool,
    /// Stored in the face now
    pub on_hand: i64,
    /// On hand less pending picks
    pub available: i64,
    /// The live REPLENISH task, if any
    pub task_id: Option<i64>,
    pub task_qty: Option<i64>,
    pub task_status: Option<String>,
}

const FACE_SELECT: &str = "SELECT f.id, f.warehouse_id, f.storage_id, ss.name AS storage_name, ss.scan_code AS storage_scan_code, f.sku,
        i.name AS item_name, f.min_qty, f.max_qty, f.replenish_uom, f.active,
        COALESCE((SELECT SUM(l.item_qty) FROM lots l WHERE l.storage_id = f.storage_id AND l.sku = f.sku AND l.status = 'STORED' AND l.active), 0) AS on_hand,
        COALESCE((SELECT SUM(l.item_qty) FROM lots l WHERE l.storage_id = f.storage_id AND l.sku = f.sku AND l.status = 'STORED' AND l.active), 0)
          - COALESCE((SELECT SUM(p.qty) FROM picks p JOIN lots l ON l.id = p.lot_id
                WHERE l.storage_id = f.storage_id AND l.sku = f.sku AND l.status = 'STORED' AND l.active AND p.status = 'PENDING'), 0) AS available,
        t.id AS task_id, t.qty AS task_qty, t.status AS task_status
    FROM pick_faces f
    JOIN storage_space ss ON ss.id = f.storage_id
    LEFT JOIN items i ON i.sku = f.sku
    LEFT JOIN work_tasks t ON t.id = (SELECT MAX(w.id) FROM work_tasks w WHERE w.kind = 'REPLENISH' AND w.ref_type = 'PICK_FACE' AND w.ref_id = f.id
        AND w.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND w.active)";

/// Creating or changing a pick face. Quantities are in `uom` (base units when left out).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PickFaceDto {
    pub storage_id: i64,
    pub sku: String,
    pub min_qty: i64,
    pub max_qty: i64,
    /// The unit min and max are entered in
    pub uom: Option<String>,
    pub replenish_uom: Option<String>,
    pub active: Option<bool>,
}

/// What a replenishment run did.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReplenishmentRun {
    /// REPLENISH tasks created
    pub created: Vec<i64>,
    /// Faces below min with no reserve stock to refill them
    pub no_reserve: Vec<PickFace>,
}

pub async fn find_face(conn: &mut SqliteConnection, id: i64) -> FlowResult<PickFace> {
    query_as(sqlx::AssertSqlSafe(format!("{FACE_SELECT} WHERE f.id = ?")))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Pick face {id}")))
}

pub async fn find_faces(conn: &mut SqliteConnection, warehouse_id: Option<i64>, sku: Option<&str>, storage_id: Option<i64>, all: bool) -> FlowResult<Vec<PickFace>> {
    Ok(query_as(sqlx::AssertSqlSafe(format!(
        "{FACE_SELECT} WHERE (? IS NULL OR f.warehouse_id = ?) AND (? IS NULL OR f.sku = ?) AND (? IS NULL OR f.storage_id = ?) AND (? OR f.active)
         ORDER BY ss.name, f.sku"
    )))
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(sku)
    .bind(sku)
    .bind(storage_id)
    .bind(storage_id)
    .bind(all)
    .fetch_all(&mut *conn)
    .await?)
}

/// Base units in one `uom` of `sku` (1 for none).
async fn factor(conn: &mut SqliteConnection, sku: &str, uom: Option<&str>) -> FlowResult<i64> {
    match uom.map(str::trim).filter(|u| !u.is_empty()) {
        Some(u) => Ok(crate::inventory::uom::to_base(conn, sku, None, Some(u), 1).await?.1),
        None => Ok(1),
    }
}

async fn validate(conn: &mut SqliteConnection, dto: &PickFaceDto, except: Option<i64>) -> FlowResult<(i64, String, i64, i64, Option<String>)> {
    let sku = dto.sku.trim().to_string();
    let exists: Option<i64> = query_scalar("SELECT id FROM items WHERE sku = ? AND active").bind(&sku).fetch_optional(&mut *conn).await?;
    if exists.is_none() {
        return Err(FlowError::Invalid(format!("No item {sku}")));
    }
    let loc = moves::location(&mut *conn, dto.storage_id, None).await?;
    if matches!(loc.space_type.as_deref(), Some("QUARANTINE") | Some("CROSS_DOCK")) {
        return Err(FlowError::Invalid(format!("{} is a {} location, not a pick face", loc.name, loc.space_type.unwrap_or_default().to_lowercase())));
    }
    let f = factor(&mut *conn, &sku, dto.uom.as_deref()).await?;
    let (min, max) = (dto.min_qty * f, dto.max_qty * f);
    if min < 0 || max <= 0 || max < min {
        return Err(FlowError::Invalid("Give 0 ≤ min ≤ max, and max above 0".to_string()));
    }
    let replenish_uom = dto.replenish_uom.as_deref().map(|u| u.trim().to_ascii_uppercase()).filter(|u| !u.is_empty());
    let step = factor(&mut *conn, &sku, replenish_uom.as_deref()).await?;
    if step > max {
        return Err(FlowError::Invalid(format!("One {} is {step}, more than the face's max {max}", replenish_uom.unwrap_or_default())));
    }
    let taken: Option<String> = query_scalar("SELECT sku FROM pick_faces WHERE storage_id = ? AND active AND id IS NOT ?")
        .bind(dto.storage_id)
        .bind(except)
        .fetch_optional(&mut *conn)
        .await?;
    if dto.active != Some(false)
        && let Some(other) = taken
    {
        return Err(FlowError::Conflict(format!("{} is already the pick face for {other}", loc.name)));
    }
    Ok((loc.warehouse_id, sku, min, max, replenish_uom))
}

pub async fn create_face(conn: &mut SqliteConnection, dto: &PickFaceDto, user_id: i64) -> FlowResult<i64> {
    let (warehouse_id, sku, min, max, replenish_uom) = validate(&mut *conn, dto, None).await?;
    Ok(sqlx::query_scalar::<_, i64>(
        "INSERT INTO pick_faces (warehouse_id, storage_id, sku, min_qty, max_qty, replenish_uom, active, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(warehouse_id)
    .bind(dto.storage_id)
    .bind(sku)
    .bind(min)
    .bind(max)
    .bind(replenish_uom)
    .bind(dto.active.unwrap_or(true))
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    )
}

pub async fn update_face(conn: &mut SqliteConnection, id: i64, dto: &PickFaceDto, user_id: i64) -> FlowResult<()> {
    find_face(&mut *conn, id).await?;
    let (warehouse_id, sku, min, max, replenish_uom) = validate(&mut *conn, dto, Some(id)).await?;
    query(
        "UPDATE pick_faces SET warehouse_id = ?, storage_id = ?, sku = ?, min_qty = ?, max_qty = ?, replenish_uom = ?, active = ?,
            updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
    )
    .bind(warehouse_id)
    .bind(dto.storage_id)
    .bind(sku)
    .bind(min)
    .bind(max)
    .bind(replenish_uom)
    .bind(dto.active.unwrap_or(true))
    .bind(user_id)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Retires a face and cancels its open replenishment.
pub async fn delete_face(conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<()> {
    find_face(&mut *conn, id).await?;
    query("UPDATE pick_faces SET active = FALSE, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user_id).bind(id).execute(&mut *conn).await?;
    query(
        "UPDATE work_tasks SET status = 'CANCELLED', finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE kind = 'REPLENISH' AND ref_type = 'PICK_FACE' AND ref_id = ? AND status = 'OPEN' AND active",
    )
    .bind(user_id)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[derive(FromRow)]
struct ReserveLot {
    id: i64,
    item_qty: i64,
}

/// Reserve lots for a face, first to expire first.
async fn reserve_lots(conn: &mut SqliteConnection, face: &PickFace) -> FlowResult<Vec<(i64, i64)>> {
    let lots: Vec<ReserveLot> = query_as(
        "SELECT l.id, l.item_qty FROM lots l JOIN storage_space ss ON ss.id = l.storage_id
         WHERE l.warehouse_id = ? AND l.sku = ? AND l.status = 'STORED' AND l.active AND l.item_qty > 0
           AND COALESCE(ss.space_type, '') NOT IN ('QUARANTINE', 'CROSS_DOCK')
           AND NOT EXISTS (SELECT 1 FROM pick_faces f WHERE f.storage_id = l.storage_id AND f.active)
           AND NOT EXISTS (SELECT 1 FROM lot_holds_v h WHERE h.lot_id = l.id)
           AND (l.item_best_by_date IS NULL OR datetime(l.item_best_by_date) > datetime('now'))
         ORDER BY l.item_best_by_date IS NULL, datetime(l.item_best_by_date), l.id",
    )
    .bind(face.warehouse_id)
    .bind(&face.sku)
    .fetch_all(&mut *conn)
    .await?;
    let mut free = Vec::new();
    for lot in lots {
        let qty = lot.item_qty - moves::reserved_qty(&mut *conn, lot.id, None).await?;
        if qty > 0 {
            free.push((lot.id, qty));
        }
    }
    Ok(free)
}

/// What a face should get: up to max, in whole `step`s, from `free`. An empty face takes one
/// step even when that passes max (better a little over than nothing to pick).
pub fn refill_qty(available: i64, max: i64, step: i64, free: i64) -> i64 {
    let step = step.max(1);
    let wanted = ((max - available).max(0) / step) * step;
    let qty = wanted.min((free / step) * step);
    if qty == 0 && available <= 0 && free > 0 { step.min(free) } else { qty }
}

/// The outcome of checking one face.
pub enum Check {
    /// Full enough, or already being replenished
    Fine,
    Created(i64),
    /// Below min (or urgent) with no reserve stock
    NoReserve,
}

/// Checks one face: below min (or `urgent`, when a pick is short), with no live REPLENISH task,
/// creates one from the first reserve lot by FEFO. An urgent check makes a live task urgent.
pub async fn check_face(conn: &mut SqliteConnection, face: &PickFace, urgent: bool, user_id: i64) -> FlowResult<Check> {
    // A face on hold isn't refilled until it is released (KI-80)
    if !face.active || crate::quality::service::location_held(&mut *conn, face.storage_id).await? {
        return Ok(Check::Fine);
    }
    if let Some(task) = face.task_id {
        if urgent {
            query("UPDATE work_tasks SET priority = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND priority > ?")
                .bind(URGENT)
                .bind(user_id)
                .bind(task)
                .bind(URGENT)
                .execute(&mut *conn)
                .await?;
        }
        return Ok(Check::Fine);
    }
    if face.available >= face.min_qty && !(urgent && face.available < face.max_qty) {
        return Ok(Check::Fine);
    }
    let step = factor(&mut *conn, &face.sku, face.replenish_uom.as_deref()).await?;
    for (lot, free) in reserve_lots(&mut *conn, face).await? {
        let qty = refill_qty(face.available, face.max_qty, step, free);
        if qty <= 0 {
            continue;
        }
        let dto = MoveTaskDto {
            lot_id: Some(lot),
            qty: Some(qty),
            to_storage_id: Some(face.storage_id),
            priority: Some(if urgent { URGENT } else { ROUTINE }),
            note: Some(format!("Refill {} ({} of {}..{})", face.storage_name, face.available, face.min_qty, face.max_qty)),
            ..Default::default()
        };
        let id = moves::create_task(&mut *conn, task_kind::REPLENISH, &dto, (Some(REF_PICK_FACE), Some(face.id)), user_id).await?;
        return Ok(Check::Created(id));
    }
    Ok(Check::NoReserve)
}

/// Checks every active face of a warehouse (all warehouses for `None`).
pub async fn run(conn: &mut SqliteConnection, warehouse_id: Option<i64>, user_id: i64) -> FlowResult<ReplenishmentRun> {
    let mut result = ReplenishmentRun::default();
    for face in find_faces(&mut *conn, warehouse_id, None, None, false).await? {
        match check_face(&mut *conn, &face, false, user_id).await? {
            Check::Created(id) => result.created.push(id),
            Check::NoReserve => result.no_reserve.push(face),
            Check::Fine => {}
        }
    }
    Ok(result)
}

/// After a pick from `storage_id`: refill its face when it fell below min.
pub async fn after_pick(conn: &mut SqliteConnection, storage_id: Option<i64>, sku: &str, user_id: i64) -> FlowResult<()> {
    let Some(storage_id) = storage_id else { return Ok(()) };
    for face in find_faces(&mut *conn, None, Some(sku), Some(storage_id), false).await? {
        check_face(&mut *conn, &face, false, user_id).await?;
    }
    Ok(())
}

/// When a SKU is short (allocation, or a short pick at a face): urgent replenishment of its
/// faces in the warehouse, or only the face at `storage_id`.
pub async fn on_short(conn: &mut SqliteConnection, warehouse_id: i64, sku: &str, storage_id: Option<i64>, user_id: i64) -> FlowResult<()> {
    for face in find_faces(&mut *conn, Some(warehouse_id), Some(sku), storage_id, false).await? {
        check_face(&mut *conn, &face, true, user_id).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::refill_qty;

    #[test]
    fn refill_rounds_down_to_the_unit_and_caps_at_max() {
        assert_eq!(refill_qty(10, 100, 12, 500), 84);
        assert_eq!(refill_qty(10, 100, 1, 500), 90);
        assert_eq!(refill_qty(10, 100, 12, 30), 24);
        assert_eq!(refill_qty(95, 100, 12, 500), 0);
        assert_eq!(refill_qty(0, 10, 12, 500), 12, "an empty face takes one case");
        assert_eq!(refill_qty(0, 10, 12, 5), 5);
    }
}
