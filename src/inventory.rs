use crate::auth::jwt_auth;
use crate::common::{AppState, DbError, ServiceError};
use crate::model::{ItemSummary, Lot, LotItem};
use actix_web::{get, web, Error, HttpResponse};
use log::info;
use sqlx::{query, query_as, MySqlConnection};

pub async fn add_to_inventory(lot: Lot, conn: &mut MySqlConnection) -> Result<u64, DbError> {
    let result = query(
        "INSERT INTO lots 
        (warehouse_id,item_code,item_best_by_date,item_qty,scan_code,pallet_id,shelf_space_id) 
        VALUES (?,?,?,?,?,?,?)",
    )
    .bind(lot.warehouse_id)
    .bind(lot.item_code)
    .bind(lot.item_best_by_date)
    .bind(lot.item_qty)
    .bind(lot.scan_code)
    .bind(lot.pallet_id)
    .bind(lot.shelf_space_id)
    .execute(conn)
    .await?;

    Ok(result.last_insert_id())
}

pub async fn find_all_inventory(app_state: &AppState) -> Result<Vec<LotItem>, DbError> {
    let exceptions = query_as("SELECT *,lots.id AS lot_id, items.id AS item_id FROM lots JOIN items ON lots.item_code = items.id WHERE warehouse_id is not NULL")
        .fetch_all(&app_state.pool).await?;
    Ok(exceptions)
}

pub async fn find_inventory_by_item_code(
    item_code: u64,
    app_state: &AppState,
) -> Result<Vec<Lot>, DbError> {
    let exceptions =
        query_as("SELECT * FROM lots WHERE warehouse_id IS NOT NULL AND lots.item_code = ?")
            .bind(item_code)
            .fetch_all(&app_state.pool)
            .await?;
    Ok(exceptions)
}

pub async fn inventory_summary(app_state: &AppState) -> Result<Vec<ItemSummary>, DbError> {
    let summary = query_as("SELECT * FROM items JOIN
    (SELECT item_code, CAST(SUM(item_qty) AS INT) AS item_qty, count(1) AS num_of_lots, min(item_best_by_date) best_by_date FROM lots WHERE warehouse_id is not null GROUP BY item_code) lots ON lots.item_code = items.id")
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
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let inventory = inventory_summary(&app_state)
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
    path: web::Path<u64>,
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    let lots = find_inventory_by_item_code(id, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} inventory lots", lots.len());
    Ok(HttpResponse::Ok().json(lots))
}
