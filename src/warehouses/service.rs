use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::DbError;
use chrono::NaiveDate;
use sqlx::{query_as, query, MySqlPool};

use super::{domain::*, CreateWarehouseDto};

pub async fn find_all_warehouses(conn: &MySqlPool) -> Result<Vec<Warehouse>, DbError> {
    let warehouses = query_as("SELECT * FROM warehouses").fetch_all(conn).await?;
    Ok(warehouses)
}

pub async fn find_all_warehouses_summary(conn: &MySqlPool) -> Result<Vec<WarehouseSummary>, DbError> {
    let warehouses = query_as("SELECT w.*, ifnull(concat(a.street1,' ',a.city,',',a.state,' ',a.postal_code), '') address FROM warehouses w LEFT JOIN addresses a ON w.address_id = a.id").fetch_all(conn).await?;
    Ok(warehouses)
}

pub async fn create_new_warehouse(user: &AuthenticatedUser,  warehouse: &CreateWarehouseDto, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO warehouses (name, created_by, updated_by) VALUES (?, ?, ?)")
        .bind(&warehouse.name)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}
pub async fn find_workers_for_warehouse(
    warehouse_id: u64,
    pool: &MySqlPool,
) -> Result<Vec<WorkerSummary>, DbError> {
    let workers: Vec<WorkerSummary> = query_as("SELECT 
        w.id
        ,w.user_id
        ,u.username
        ,u.email_address
        ,role
        ,first_name
        ,last_name
        ,phone_number
        ,default_shift_number
        ,d.badge_code
        ,d.badge_pin
        ,case when default_shift_number = 1 then 'Morning' when default_shift_number = 2 then 'Swing' when default_shift_number = 3 then 'Overnight' else 'Unspecified' end AS shift
        ,default_warehouse_id
        ,wh.name AS warehouse
        ,skills
        ,w.address_id
        ,street1
        ,street2
        ,city
        ,state
        ,region
        ,country
        ,postal_code
        ,w.created_at
        ,w.updated_at
        ,w.created_by
        ,w.updated_by
        ,w.active
    FROM workers w 
    JOIN users u ON w.user_id = u.id
    JOIN warehouses wh ON w.default_warehouse_id = wh.id
    LEFT JOIN user_devices d ON w.user_id = d.user_id
    LEFT JOIN addresses a ON w.address_id = a.id
    WHERE ? = 0 OR default_warehouse_id = ?")
        .bind(&warehouse_id)
        .bind(&warehouse_id)
        .fetch_all(pool).await?;
    Ok(workers)

}

pub async fn save_worker(user: &AuthenticatedUser, worker: &Worker, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO workers (user_id, phone_number, default_warehouse_id, default_shift_number, skills, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(&worker.user_id)
        .bind(&worker.phone_number)
        .bind(&worker.default_warehouse_id)
        .bind(&worker.default_shift_number)
        .bind(&worker.skills)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

pub async fn find_schedules_for_shift_id(
    shift_id: &String,
    pool: &MySqlPool,
) -> Result<Vec<Schedule>, DbError> {
    let schedules: Vec<Schedule> = query_as("SELECT * FROM schedules WHERE shift_id = ?")
        .bind(&shift_id)
        .fetch_all(pool).await?;
    Ok(schedules)
}

pub async fn find_schedules_for_timeframe(
    warehouse_id: u64,
    start_time: &NaiveDate,
    end_time: &NaiveDate,
    pool: &MySqlPool,
) -> Result<Vec<Schedule>, DbError> {
    let schedules: Vec<Schedule> = query_as("SELECT * FROM schedules WHERE start_date >= ? AND end_date <= ? AND (warehouse_id = ? OR ? = 0)")
        .bind(&start_time)
        .bind(&end_time)
        .bind(warehouse_id)
        .bind(warehouse_id)
        .fetch_all(pool).await?;
    Ok(schedules)
}

pub async fn find_all_storages_for_warehouse(warehouse_id: u64, conn: &MySqlPool) -> Result<Vec<Storage>, DbError> {
    let warehouses = query_as("SELECT * FROM storage_space WHERE warehouse_id=?")
    .bind(warehouse_id)
    .fetch_all(conn).await?;
    Ok(warehouses)
}

pub async fn find_storage(warehouse_id: u64, id: u64, conn: &MySqlPool) -> Result<Storage, DbError> {
    let warehouses = query_as("SELECT * FROM storage_space WHERE warehouse_id=? AND id=?")
    .bind(warehouse_id)
    .bind(id)
    .fetch_one(conn).await?;
    Ok(warehouses)
}


pub async fn save_storage(user: &AuthenticatedUser, warehouse_id: u64, storage: &Storage, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO storage_space 
        (name, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, temperture, created_by, updated_by) VALUES 
        (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&storage.name)
        .bind(&storage.space_type)
        .bind(&storage.scan_code)
        .bind(&warehouse_id)
        .bind(&storage.shelf_width)
        .bind(&storage.shelf_height)
        .bind(&storage.shelf_depth)
        .bind(&storage.temperture)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

pub async fn update_storage(user: &AuthenticatedUser, warehouse_id: u64, id: u64, storage: &Storage, pool: &MySqlPool) -> Result<u64, DbError> {
    let _old: Storage = find_storage(warehouse_id, id, pool).await?;
    let result = query("UPDATE storage_space SET
        name=?, space_type=?, scan_code=?, shelf_width=?, shelf_height=?, shelf_depth=?, temperture=?, updated_by=?
        WHERE id = ? AND warehouse_id = ?") 
        .bind(&storage.name)
        .bind(&storage.space_type)
        .bind(&storage.scan_code)
        .bind(&storage.shelf_width)
        .bind(&storage.shelf_height)
        .bind(&storage.shelf_depth)
        .bind(&storage.temperture)
        .bind(&user.user_id)
        .bind(&id)
        .bind(&warehouse_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

pub async fn update_pin(user: &AuthenticatedUser, worker_id: &u64, pin: &WorkerPin, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("UPDATE workers SET badge_pin = ?, updated_by = ? WHERE id = ? AND badge_code = ?") 
        .bind(&pin.badge_pin)
        .bind(&user.user_id)
        .bind(&worker_id)
        .bind(&pin.badge_code)
        .execute(pool).await?;
    Ok(result.rows_affected())
}
