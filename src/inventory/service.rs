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

pub async fn save_item(user: AuthenticatedUser, body: Item, app_state: &AppState) -> Result<i64, DbError> {
    let mut conn: sqlx::Transaction<'_, sqlx::Sqlite> = app_state.pool.begin().await?;
    let result = query(
        "INSERT INTO items 
        (prefered_warehouse_id,sku,name,default_uom,safety_stock_qty,saftey_stock_reorder_qty,prefered_vendor_id,default_uom_weight,default_uom_height,default_uom_width,default_uom_depth,temperture_max,temperture_min, created_by, updated_by) 
        VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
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
    .bind(&user.user_id)
    .bind(&user.user_id)
    .execute(&mut *conn)
    .await?;

    let item_id = result.last_insert_rowid();
    conn.commit().await?;
    Ok(item_id)
}

///
/// Finds all inventory for all warehouses
/// 
pub async fn find_all_inventory(app_state: &AppState) -> Result<Vec<LotItem>, DbError> {
    let exceptions = query_as("SELECT *,lots.id AS lot_id, items.id AS item_id FROM lots JOIN items ON lots.sku = items.sku WHERE warehouse_id is not NULL")
        .fetch_all(&app_state.pool).await?;
    Ok(exceptions)
}

pub async fn find_all_inventory_by_sku(
    sku: String,
    app_state: &AppState,
) -> Result<Vec<LotDto>, DbError> {
    let inventory: Vec<Lot> =
        query_as("SELECT * FROM lots WHERE warehouse_id IS NOT NULL AND lots.sku = ?")
            .bind(sku)
            .fetch_all(&app_state.pool)
            .await?;
    Ok(inventory.into_iter().map(|lot| (&lot).into()).collect())
}

pub async fn find_all_inventory_summary(warehouse_id: i64, app_state: &AppState) -> Result<Vec<ItemSummary>, DbError> {
    let summary = query_as("SELECT * FROM items JOIN
        (SELECT sku, CAST(SUM(item_qty) AS INT) AS item_qty, count(1) AS num_of_lots, min(item_best_by_date) best_by_date FROM lots WHERE warehouse_id = ? OR ? = 0 GROUP BY sku) lots ON lots.sku = items.sku")
            .bind(warehouse_id)
            .bind(warehouse_id)
            .fetch_all(&app_state.pool).await?;
    Ok(summary)
}

/// Creates items whose SKU is new and updates the ones that exist, in one transaction.
/// If a SKU appears more than once in `items`, the last entry wins. Returns (created, updated).
pub async fn sync_items(user: AuthenticatedUser, items : Vec<ItemDto>, app_state: &AppState) -> Result<(usize, usize), DbError> {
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

    let mut conn: sqlx::Transaction<'_, sqlx::Sqlite> = app_state.pool.begin().await?;

    let mut existing_items: Vec<Item> = Vec::new();
    // SQLite allows up to 32766 bound values; stay well under it.
    for chunk in unique.chunks(500) {
        let placeholders = vec!["?"; chunk.len()].join(",");
        let sql = format!("SELECT * FROM items WHERE sku IN ({placeholders})");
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
        (prefered_warehouse_id,sku,name,default_uom,safety_stock_qty,saftey_stock_reorder_qty,prefered_vendor_id,default_uom_weight,default_uom_height,default_uom_width,default_uom_depth,temperture_max,temperture_min, created_by, updated_by) 
        VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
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
        .bind(user.user_id)
        .bind(user.user_id)
        .execute(&mut *conn)
        .await?;
    }

    // TODO: The logic here is a bit weak, it will update all fields even if they are the same.
    // We should only update fields that have changed.
    // This is especially important for fields that are nullable, as we don't want to overwrite
    // existing values with nulls.
    let update_items = compare_items(existing_items, sync_items);
    let number_updated = update_items.len();
    for item in update_items {
        query("UPDATE items SET name=?, prefered_warehouse_id=?,default_uom=?,safety_stock_qty=?,saftey_stock_reorder_qty=?,prefered_vendor_id=?,default_uom_weight=?,default_uom_height=?,default_uom_width=?,default_uom_depth=?,temperture_max=?,temperture_min=?, updated_by=? WHERE id=?")
        .bind(&item.name)
        .bind(item.prefered_warehouse_id)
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
        .bind(user.user_id)
        .bind(item.id)
        .execute(&mut *conn)
        .await?;
    }

    conn.commit().await?;
    Ok((number_created, number_updated))
}

fn compare_items(existing_items: Vec<Item>, sync_items: Vec<&ItemDto>) -> Vec<Item> {
    let mut items_to_update: Vec<Item> = vec![];
    for existing_item in existing_items {
        if let Some(sync_item) = sync_items.iter().find(|item| item.sku == existing_item.sku) {
            let updated_item = Item {
                id: existing_item.id,
                prefered_warehouse_id: sync_item.prefered_warehouse_id,
                sku: sync_item.sku.clone(),
                name: sync_item.name.clone(),
                default_uom: sync_item.default_uom.clone(),
                safety_stock_qty: sync_item.safety_stock_qty,
                saftey_stock_reorder_qty: sync_item.saftey_stock_reorder_qty,
                prefered_vendor_id: sync_item.prefered_vendor_id,
                default_uom_weight: sync_item.default_uom_weight,
                default_uom_height: sync_item.default_uom_height,
                default_uom_width: sync_item.default_uom_width,
                default_uom_depth: sync_item.default_uom_depth,
                temperture_max: sync_item.temperture_max,
                temperture_min: sync_item.temperture_min,
                image_id: sync_item.image_id.clone(),
                // created_by: existing_item.created_by,
                // created_at: existing_item.created_at,
                // updated_by: existing_item.updated_by,
                // updated_at: existing_item.updated_at,
            };
            items_to_update.push(updated_item);
        }
    }
    items_to_update
}
