use crate::{auth::jwt_auth::AuthenticatedUser, common::IdResult};
use crate::common::DbError;
use sqlx::{query, query_as, SqlitePool};

use super::domain::*;







pub async fn find_all_storages_for_warehouse(warehouse_id: i64, conn: &SqlitePool) -> Result<Vec<Storage>, DbError> {
    let warehouses = query_as("SELECT id,name,storage_region,space_type,scan_code,warehouse_id,CAST(shelf_width AS FLOAT) AS shelf_width,CAST(shelf_height AS FLOAT) AS shelf_height,CAST(shelf_depth AS FLOAT) AS shelf_depth,CAST(temperture AS FLOAT) AS temperture,capacity,map_x,map_y,map_width,map_height,level_height,max_weight,slottable,created_at,updated_at,created_by,updated_by,active FROM storage_space WHERE warehouse_id=?")
    .bind(warehouse_id)
    .fetch_all(conn).await?;
    Ok(warehouses)
}

pub async fn find_storage(warehouse_id: i64, id: i64, conn: &SqlitePool) -> Result<Storage, DbError> {
    let warehouses = query_as("SELECT id,name,storage_region,space_type,scan_code,warehouse_id,CAST(shelf_width AS FLOAT) AS shelf_width,CAST(shelf_height AS FLOAT) AS shelf_height,CAST(shelf_depth AS FLOAT) AS shelf_depth,CAST(temperture AS FLOAT) AS temperture,capacity,map_x,map_y,map_width,map_height,level_height,max_weight,slottable,created_at,updated_at,created_by,updated_by,active FROM storage_space WHERE warehouse_id=? AND id=?")
    .bind(warehouse_id)
    .bind(id)
    .fetch_one(conn).await?;
    Ok(warehouses)
}


pub async fn save_storage(user: &AuthenticatedUser, warehouse_id: i64, storage: &Storage, pool: &SqlitePool) -> IdResult {
    let result = query("INSERT INTO storage_space 
        (name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, temperture,
         capacity, map_x, map_y, map_width, map_height, level_height, max_weight, slottable, created_by, updated_by) VALUES
        (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&storage.name)
        .bind(&storage.storage_region)
        .bind(&storage.space_type)
        .bind(&storage.scan_code)
        .bind(&warehouse_id)
        .bind(&storage.shelf_width)
        .bind(&storage.shelf_height)
        .bind(&storage.shelf_depth)
        .bind(&storage.temperture)
        .bind(storage.capacity)
        .bind(storage.map_x)
        .bind(storage.map_y)
        .bind(storage.map_width)
        .bind(storage.map_height)
        .bind(storage.level_height)
        .bind(storage.max_weight)
        .bind(storage.slottable.unwrap_or(true))
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_rowid())
}

/// Updates a storage space and returns its id. Fails if it doesn't exist in the warehouse.
pub async fn update_storage(user: &AuthenticatedUser, warehouse_id: i64, id: i64, storage: &Storage, pool: &SqlitePool) -> IdResult {
    let result = query("UPDATE storage_space SET
        name=?, storage_region=?, space_type=?, scan_code=?, shelf_width=?, shelf_height=?, shelf_depth=?, temperture=?,
        capacity=?, map_x=?, map_y=?, map_width=?, map_height=?, level_height=?, max_weight=?, slottable=COALESCE(?, slottable), updated_by=?,
        updated_at=CURRENT_TIMESTAMP
        WHERE id = ? AND warehouse_id = ?") 
        .bind(&storage.name)
        .bind(&storage.storage_region)
        .bind(&storage.space_type)
        .bind(&storage.scan_code)
        .bind(&storage.shelf_width)
        .bind(&storage.shelf_height)
        .bind(&storage.shelf_depth)
        .bind(&storage.temperture)
        .bind(storage.capacity)
        .bind(storage.map_x)
        .bind(storage.map_y)
        .bind(storage.map_width)
        .bind(storage.map_height)
        .bind(storage.level_height)
        .bind(storage.max_weight)
        .bind(storage.slottable)
        .bind(&user.user_id)
        .bind(&id)
        .bind(&warehouse_id)
        .execute(pool).await?;
    if result.rows_affected() == 0 {
        return Err(DbError::from(format!("No storage space {id} in warehouse {warehouse_id}")));
    }
    Ok(id)
}
