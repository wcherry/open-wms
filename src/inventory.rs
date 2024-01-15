use std::collections::HashMap;

use crate::auth::jwt_auth::{self, AuthenticatedUser};
use crate::common::{AppState, DbError, ServiceError, has_admin_role};
use crate::model::{ItemSummary, Lot, LotItem, Item};
use actix_web::{get, post, web, Error, HttpResponse};
use crate::dto::CreateResponseDto;
use log::info;
use sqlx::{query, query_as, MySqlConnection};

pub async fn add_to_inventory(user: &AuthenticatedUser, lot: &Lot, conn: &mut MySqlConnection) -> Result<u64, DbError> {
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

pub async fn find_all_inventory(app_state: &AppState) -> Result<Vec<LotItem>, DbError> {
    let exceptions = query_as("SELECT *,lots.id AS lot_id, items.id AS item_id FROM lots JOIN items ON lots.sku = items.sku WHERE warehouse_id is not NULL")
        .fetch_all(&app_state.pool).await?;
    Ok(exceptions)
}

pub async fn find_inventory_by_sku(
    sku: String,
    app_state: &AppState,
) -> Result<Vec<Lot>, DbError> {
    let exceptions =
        query_as("SELECT * FROM lots WHERE warehouse_id IS NOT NULL AND lots.sku = ?")
            .bind(sku)
            .fetch_all(&app_state.pool)
            .await?;
    Ok(exceptions)
}

pub async fn inventory_summary(warehouse_id: u64, app_state: &AppState) -> Result<Vec<ItemSummary>, DbError> {
    let summary = query_as("SELECT * FROM items JOIN
        (SELECT sku, CAST(SUM(item_qty) AS INT) AS item_qty, count(1) AS num_of_lots, min(item_best_by_date) best_by_date FROM lots WHERE warehouse_id = ? OR ? = 0 GROUP BY sku) lots ON lots.sku = items.sku")
            .bind(warehouse_id)
            .bind(warehouse_id)
            .fetch_all(&app_state.pool).await?;
    Ok(summary)
}

///
/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Inventory",
    path = "/api/inventory",    
    responses(
        (status = 200, description = "Successfully returned all inventory")
    ),
)]
#[get("/inventory")]
pub async fn get_inventory(
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: jwt_auth::AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query.get("warehouseId").unwrap_or(&"0".to_string()).parse::<u64>().unwrap_or_default();
    let inventory = inventory_summary(warehouse_id, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} inventory", inventory.len());
    Ok(HttpResponse::Ok().json(inventory))
}

/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Inventory",
    path = "/api/inventory/{id}/lots",    
    responses(
        (status = 200, description = "Successfully returned all inventory")
    ),
)]
#[get("/inventory/{id}/lots")]
pub async fn get_inventory_for_item(
    path: web::Path<String>,
    _jwt: jwt_auth::AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let sku: String = path.into_inner();
    let lots = find_inventory_by_sku(sku, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} inventory lots", lots.len());
    Ok(HttpResponse::Ok().json(lots))
}

/// Define a new item
///
#[utoipa::path(
    post,
    tag = "Inventory",
    path = "/api/item",    
    responses(
        (status = 200, description = "Successfully added an item")
    ),
)]
#[post("/item")]
pub async fn post_item(
    web::Json(body): web::Json<Item>,
    auth: jwt_auth::AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    has_admin_role(&auth)?;
    let item_id = save_item(auth, body, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Created item with  {}", item_id);
    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id: item_id,
        message: String::from("Created new item"),
    }))
}
