use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, DbError};
use crate::loads::{Lot, LotDto};
use crate::model::LotItem;
use sqlx::{query, query_as, MySqlConnection};

use super::domain::*;

pub async fn add_to_inventory(user: &AuthenticatedUser, lot: &LotDto, conn: &mut MySqlConnection) -> Result<u64, DbError> {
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

    Ok(result.last_insert_id())
}

pub async fn save_item(user: AuthenticatedUser, body: Item, app_state: &AppState) -> Result<u64, DbError> {
    let mut conn: sqlx::Transaction<'_, sqlx::MySql> = app_state.pool.begin().await?;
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
    .execute(&mut conn)
    .await?;

    let item_id = result.last_insert_id();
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

pub async fn find_all_inventory_summary(warehouse_id: u64, app_state: &AppState) -> Result<Vec<ItemSummary>, DbError> {
    let summary = query_as("SELECT * FROM items JOIN
        (SELECT sku, CAST(SUM(item_qty) AS INT) AS item_qty, count(1) AS num_of_lots, min(item_best_by_date) best_by_date FROM lots WHERE warehouse_id = ? OR ? = 0 GROUP BY sku) lots ON lots.sku = items.sku")
            .bind(warehouse_id)
            .bind(warehouse_id)
            .fetch_all(&app_state.pool).await?;
    Ok(summary)
}

