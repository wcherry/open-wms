use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, DbError};
use crate::loads::{Lot, LotDto};
use crate::model::LotItem;
use sqlx::{query, query_as, SqliteConnection};

use super::domain::*;
use super::dto::ItemDto;

pub async fn _add_to_inventory(user: &AuthenticatedUser, lot: &LotDto, conn: &mut SqliteConnection) -> Result<i64, DbError> {
    let result = query(
        "INSERT INTO lots 
        (warehouse_id,sku,item_best_by_date,item_qty,scan_code,pallet_id,storage_id, created_by, updated_by) 
        VALUES (?,?,?,?,?,?,?,?,?)",
    )
    .bind(&lot.warehouse_id)
    .bind(&lot.sku.clone())
    .bind(&lot.item_best_by_date)
    .bind(&lot.item_qty)
    .bind(&lot.scan_code.clone())
    .bind(&lot.pallet_id)
    .bind(&lot.storage_id)
    .bind(&user.user_id)
    .bind(&user.user_id)
    .execute(conn)
    .await?;

    Ok(result.last_insert_rowid())
}

/// Adds an item (`POST /items`, the web app's New item form). Refused with the reason: no SKU or
/// name, a SKU in use, a negative size, weight or cost, or a temperature range upside down.
pub async fn save_item(user: AuthenticatedUser, mut body: Item, app_state: &AppState) -> crate::common::FlowResult<i64> {
    use crate::common::FlowError;
    body.sku = body.sku.trim().to_string();
    body.name = body.name.trim().to_string();
    body.default_uom = body.default_uom.as_deref().map(str::trim).filter(|u| !u.is_empty()).map(str::to_string);
    if body.sku.is_empty() || body.sku.chars().count() > 64 {
        return Err(FlowError::Invalid("The SKU is 1 to 64 characters".to_string()));
    }
    if body.name.is_empty() || body.name.chars().count() > 256 {
        return Err(FlowError::Invalid("The name is 1 to 256 characters".to_string()));
    }
    let sizes = [body.default_uom_weight, body.default_uom_height, body.default_uom_width, body.default_uom_depth, body.unit_cost];
    if sizes.iter().flatten().any(|v| !v.is_finite() || *v < 0.0) {
        return Err(FlowError::Invalid("Sizes, weight and cost can't be below 0".to_string()));
    }
    if let (Some(min), Some(max)) = (body.temperture_min, body.temperture_max) {
        if min > max {
            return Err(FlowError::Invalid("The lowest temperature is above the highest".to_string()));
        }
    }
    let mut conn: sqlx::Transaction<'_, sqlx::Sqlite> = crate::db::begin_write(&app_state.pool).await?;
    let taken: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM items WHERE sku = ?)").bind(&body.sku).fetch_one(&mut *conn).await?;
    if taken {
        return Err(FlowError::Conflict(format!("SKU {} is already an item", body.sku)));
    }
    let result = query(
        "INSERT INTO items 
        (prefered_warehouse_id,sku,name,default_uom,safety_stock_qty,saftey_stock_reorder_qty,prefered_vendor_id,default_uom_weight,default_uom_height,default_uom_width,default_uom_depth,temperture_max,temperture_min,unit_cost, created_by, updated_by) 
        VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(body.prefered_warehouse_id)
    .bind(&body.sku)
    .bind(&body.name)
    .bind(&body.default_uom)
    .bind(&body.safety_stock_qty)
    .bind(&body.saftey_stock_reorder_qty)
    .bind(&body.prefered_vendor_id)
    .bind(&body.default_uom_weight)
    .bind(&body.default_uom_height)
    .bind(&body.default_uom_width)
    .bind(&body.default_uom_depth)
    .bind(&body.temperture_max)
    .bind(&body.temperture_min)
    .bind(&body.unit_cost)
    .bind(&user.user_id)
    .bind(&user.user_id)
    .execute(&mut *conn)
    .await?;

    let item_id = result.last_insert_rowid();
    super::uom::ensure_base_units(&mut conn).await?;
    conn.commit().await?;
    Ok(item_id)
}

/// An item's columns. The size and temperature columns are DECIMAL, so SQLite stores a whole
/// number (`20.0`) as an INTEGER; CAST them so they always decode as floating point.
const ITEM_COLUMNS: &str = "items.id, items.prefered_warehouse_id, items.sku, items.name, items.default_uom,
    items.safety_stock_qty, items.saftey_stock_reorder_qty, items.prefered_vendor_id,
    CAST(items.default_uom_weight AS REAL) AS default_uom_weight, CAST(items.default_uom_height AS REAL) AS default_uom_height,
    CAST(items.default_uom_width AS REAL) AS default_uom_width, CAST(items.default_uom_depth AS REAL) AS default_uom_depth,
    CAST(items.temperture_max AS REAL) AS temperture_max, CAST(items.temperture_min AS REAL) AS temperture_min,
    items.image_id, CAST(items.unit_cost AS REAL) AS unit_cost";

///
/// Finds all inventory for all warehouses (shipped lots are gone)
/// 
pub async fn find_all_inventory(app_state: &AppState) -> Result<Vec<LotItem>, DbError> {
    let exceptions = query_as(sqlx::AssertSqlSafe(format!("SELECT {ITEM_COLUMNS}, lots.id, lots.warehouse_id, lots.sku, lots.item_best_by_date, lots.item_qty,
            lots.scan_code, lots.pallet_id, lots.storage_id, lots.id AS lot_id, items.id AS item_id
        FROM lots JOIN items ON lots.sku = items.sku WHERE lots.warehouse_id IS NOT NULL AND lots.status NOT IN ('SHIPPED', 'EXPIRED', 'REMOVED')")))
        .fetch_all(&app_state.pool).await?;
    Ok(exceptions)
}

pub async fn find_all_inventory_by_sku(
    sku: String,
    app_state: &AppState,
) -> Result<Vec<LotDto>, DbError> {
    let inventory: Vec<Lot> =
        query_as("SELECT * FROM lots WHERE warehouse_id IS NOT NULL AND lots.sku = ? AND lots.status NOT IN ('SHIPPED', 'EXPIRED', 'REMOVED')")
            .bind(sku)
            .fetch_all(&app_state.pool)
            .await?;
    let mut conn = app_state.pool.acquire().await?;
    let book = super::uom::units_for_skus(&mut conn, inventory.iter().map(|l| l.sku.clone())).await?;
    let ids: Vec<i64> = inventory.iter().filter_map(|l| l.id).collect();
    let mut held = crate::quality::service::held_reasons(&mut conn, &ids).await.map_err(|e| DbError::from(format!("{e:?}")))?;
    Ok(inventory
        .iter()
        .map(|lot| {
            let mut dto: LotDto = lot.into();
            dto.qty_display = Some(super::uom::display(book.get(&lot.sku).map(Vec::as_slice).unwrap_or(&[]), lot.item_qty));
            dto.holds = lot.id.and_then(|id| held.remove(&id));
            dto
        })
        .collect())
}

pub async fn find_all_inventory_summary(warehouse_id: i64, app_state: &AppState) -> Result<Vec<ItemSummary>, DbError> {
    let summary = query_as(sqlx::AssertSqlSafe(format!("SELECT {ITEM_COLUMNS}, lots.item_qty, lots.num_of_lots, lots.best_by_date, lots.held_qty,
        (SELECT v.abc_class FROM item_velocity v WHERE v.sku = items.sku AND v.warehouse_id = ?) AS abc_class FROM items JOIN
        (SELECT sku, CAST(SUM(item_qty) AS INT) AS item_qty, count(1) AS num_of_lots, min(item_best_by_date) best_by_date,
            CAST(COALESCE(SUM(CASE WHEN EXISTS (SELECT 1 FROM lot_holds_v h WHERE h.lot_id = lots.id) THEN item_qty END), 0) AS INT) AS held_qty
         FROM lots WHERE (warehouse_id = ? OR ? = 0) AND status NOT IN ('SHIPPED', 'EXPIRED', 'REMOVED') GROUP BY sku) lots ON lots.sku = items.sku")))
            .bind(warehouse_id)
            .bind(warehouse_id)
            .bind(warehouse_id)
            .fetch_all(&app_state.pool).await?;
    let mut summary: Vec<ItemSummary> = summary;
    let mut conn = app_state.pool.acquire().await?;
    let book = super::uom::units_for_skus(&mut conn, summary.iter().map(|s| s.sku.clone())).await?;
    for item in summary.iter_mut() {
        item.qty_display = Some(super::uom::display(book.get(&item.sku).map(Vec::as_slice).unwrap_or(&[]), item.item_qty as i64));
    }
    Ok(summary)
}

/// Creates items whose SKU is new and updates the ones that exist, in one transaction.
/// If a SKU appears more than once in `items`, the last entry wins. Returns (created, updated).
pub async fn sync_items(user: AuthenticatedUser, items : Vec<ItemDto>, app_state: &AppState) -> crate::common::FlowResult<(usize, usize)> {
    // One entry per SKU, the last one winning, in first-seen order.
    let mut unique: Vec<ItemDto> = Vec::with_capacity(items.len());
    for item in items {
        match unique.iter_mut().find(|it| it.sku == item.sku) {
            Some(existing) => *existing = item,
            None => unique.push(item),
        }
    }
    if unique.is_empty() {
        return Ok((0, 0));
    }

    let mut conn: sqlx::Transaction<'_, sqlx::Sqlite> = crate::db::begin_write(&app_state.pool).await?;

    let mut existing_items: Vec<Item> = Vec::new();
    // SQLite allows up to 32766 bound values; stay well under it.
    for chunk in unique.chunks(500) {
        let placeholders = vec!["?"; chunk.len()].join(",");
        let sql = format!("SELECT {ITEM_COLUMNS} FROM items WHERE sku IN ({placeholders})");
        let mut q = query_as::<_, Item>(sqlx::AssertSqlSafe(sql));
        for item in chunk {
            q = q.bind(&item.sku);
        }
        existing_items.extend(q.fetch_all(&mut *conn).await?);
    }
    let existing_skus = existing_items.iter().map(|item| item.sku.clone()).collect::<Vec<String>>(); 
    let new_items = unique.iter().filter(|item| !existing_skus.contains(&item.sku)).collect::<Vec<&ItemDto>>();
    let sync_items = unique.iter().filter(|item| existing_skus.contains(&item.sku)).collect::<Vec<&ItemDto>>();
    let number_created = new_items.len();
    for item in new_items {
        // The database assigns the id; an id in the request is ignored for new items.
        query("INSERT INTO items 
        (prefered_warehouse_id,sku,name,default_uom,safety_stock_qty,saftey_stock_reorder_qty,prefered_vendor_id,default_uom_weight,default_uom_height,default_uom_width,default_uom_depth,temperture_max,temperture_min,unit_cost, created_by, updated_by) 
        VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(item.prefered_warehouse_id)
        .bind(&item.sku)
        .bind(&item.name)
        .bind(&item.default_uom)
        .bind(&item.safety_stock_qty)
        .bind(&item.saftey_stock_reorder_qty)
        .bind(&item.prefered_vendor_id)
        .bind(&item.default_uom_weight)
        .bind(&item.default_uom_height)
        .bind(&item.default_uom_width)
        .bind(&item.default_uom_depth)
        .bind(&item.temperture_max)
        .bind(&item.temperture_min)
        .bind(&item.unit_cost)
        .bind(user.user_id)
        .bind(user.user_id)
        .execute(&mut *conn)
        .await?;
    }

    // A field left out (null) keeps its stored value: an ERP that sends only names and costs
    // doesn't wipe the dimensions (design.md §15.6).
    let number_updated = sync_items.len();
    for item in sync_items {
        query("UPDATE items SET name = ?,
            prefered_warehouse_id = COALESCE(?, prefered_warehouse_id), default_uom = COALESCE(?, default_uom),
            safety_stock_qty = COALESCE(?, safety_stock_qty), saftey_stock_reorder_qty = COALESCE(?, saftey_stock_reorder_qty),
            prefered_vendor_id = COALESCE(?, prefered_vendor_id), default_uom_weight = COALESCE(?, default_uom_weight),
            default_uom_height = COALESCE(?, default_uom_height), default_uom_width = COALESCE(?, default_uom_width),
            default_uom_depth = COALESCE(?, default_uom_depth), temperture_max = COALESCE(?, temperture_max),
            temperture_min = COALESCE(?, temperture_min), unit_cost = COALESCE(?, unit_cost),
            updated_by = ?, updated_at = CURRENT_TIMESTAMP
            WHERE sku = ?")
        .bind(&item.name)
        .bind(item.prefered_warehouse_id)
        .bind(&item.default_uom)
        .bind(item.safety_stock_qty)
        .bind(item.saftey_stock_reorder_qty)
        .bind(item.prefered_vendor_id)
        .bind(item.default_uom_weight)
        .bind(item.default_uom_height)
        .bind(item.default_uom_width)
        .bind(item.default_uom_depth)
        .bind(item.temperture_max)
        .bind(item.temperture_min)
        .bind(item.unit_cost)
        .bind(user.user_id)
        .bind(&item.sku)
        .execute(&mut *conn)
        .await?;
    }

    // New items get their base unit; units sent are merged into the item's (design.md §16.2).
    super::uom::ensure_base_units(&mut conn).await?;
    for item in unique.iter() {
        if let Some(uoms) = &item.uoms {
            super::uom::merge_units(&mut conn, &item.sku, uoms.clone(), user.user_id).await?;
        }
    }

    conn.commit().await?;
    Ok((number_created, number_updated))
}

