use crate::dto::AddressDto;
use crate::model::Address;
use crate::{auth::jwt_auth::AuthenticatedUser, common::IdResult};
use crate::common::DbError;
use chrono::NaiveDate;
use sqlx::{query, query_as, SqlitePool};

use super::{domain::*, CreateWarehouseDto, WarehouseDto};

pub async fn find_warehouse(warehouse_id: i64, conn: &SqlitePool) -> Result<Warehouse, DbError> {
    let warehouse: Warehouse = query_as("SELECT * FROM warehouses where id=?")
        .bind(&warehouse_id)
        .fetch_one(conn).await?;
    Ok(warehouse)
}

/*
    pub id: Option<i64>,
    pub name: String,
    #[sqlx(default)]
    pub address: Option<Address>,
    pub address_id: Option<i64>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,


*/

pub async fn find_warehouse_with_embed(warehouse_id: i64, embed: &Vec<&str>, conn: &SqlitePool) -> Result<WarehouseDto, DbError> {
    let warehouse = find_warehouse(warehouse_id, conn).await?;
    let mut warehouse: WarehouseDto = WarehouseDto::from(&warehouse);
    for e in embed {
        match *e {
            "address" => {
                let address_op: Option<Address>  = query_as("SELECT * FROM addresses where id=?")
                .bind(&warehouse.address_id)
                .fetch_optional(conn).await?;
                log::info!("Found address: {} for warehouse {}", address_op.is_some(), warehouse_id);
                match address_op {
                    Some(a) => warehouse.address = Some(AddressDto::from(&a)),
                    _ => {}
                }
        }
            _ => {}
        }
    }

    Ok(warehouse)
}

pub async fn find_all_warehouses(conn: &SqlitePool) -> Result<Vec<Warehouse>, DbError> {
    let warehouses = query_as("SELECT * FROM warehouses").fetch_all(conn).await?;
    Ok(warehouses)
}

pub async fn find_all_warehouses_summary(conn: &SqlitePool) -> Result<Vec<WarehouseSummary>, DbError> {
    let warehouses = query_as("SELECT w.*, ifnull(a.street1 || ' ' || a.city || ',' || a.state || ' ' || a.postal_code, '') address FROM warehouses w LEFT JOIN addresses a ON w.address_id = a.id").fetch_all(conn).await?;
    Ok(warehouses)
}

pub async fn create_new_warehouse(user: &AuthenticatedUser,  warehouse: &CreateWarehouseDto, pool: &SqlitePool) -> IdResult {
    let result = query("INSERT INTO warehouses (name, created_by, updated_by) VALUES (?, ?, ?)")
        .bind(&warehouse.name)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_rowid())
}
pub async fn find_workers_for_warehouse(
    warehouse_id: i64,
    pool: &SqlitePool,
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

pub async fn save_worker(user: &AuthenticatedUser, worker: &Worker, pool: &SqlitePool) -> IdResult {
    let result = query("INSERT INTO workers (user_id, phone_number, default_warehouse_id, default_shift_number, skills, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(&worker.user_id)
        .bind(&worker.phone_number)
        .bind(&worker.default_warehouse_id)
        .bind(&worker.default_shift_number)
        .bind(&worker.skills)
        .bind(&user.user_id)
        .bind(&user.user_id)
        .execute(pool).await?;
    Ok(result.last_insert_rowid())
}

/// A schedule row is one worker's assignment to one shift (`shift_workers` joined to `shifts`).
const SCHEDULE_COLUMNS: &str = "sw.id, s.warehouse_id, s.shift_id, sw.worker_id,
        s.start_time AS start_date, s.end_time AS end_date,
        sw.created_at, sw.updated_at, sw.created_by, sw.updated_by, sw.active
    FROM shift_workers sw
    JOIN shifts s ON s.id = sw.shift_id";

pub async fn find_schedules_for_shift_id(
    shift_id: &String,
    pool: &SqlitePool,
) -> Result<Vec<Schedule>, DbError> {
    let sql = format!("SELECT {SCHEDULE_COLUMNS} WHERE s.shift_id = ? ORDER BY sw.worker_id");
    let schedules: Vec<Schedule> = query_as(sqlx::AssertSqlSafe(sql))
        .bind(&shift_id)
        .fetch_all(pool).await?;
    Ok(schedules)
}

/// Shift assignments for shifts that start between `start_time` and `end_time` (both days inclusive).
pub async fn find_schedules_for_timeframe(
    warehouse_id: i64,
    start_time: &NaiveDate,
    end_time: &NaiveDate,
    pool: &SqlitePool,
) -> Result<Vec<Schedule>, DbError> {
    let sql = format!("SELECT {SCHEDULE_COLUMNS}
        WHERE datetime(s.start_time) >= datetime(?) AND datetime(s.start_time) < datetime(?, '+1 day')
          AND (s.warehouse_id = ? OR ? = 0)
        ORDER BY datetime(s.start_time), sw.worker_id");
    let schedules: Vec<Schedule> = query_as(sqlx::AssertSqlSafe(sql))
        .bind(&start_time)
        .bind(&end_time)
        .bind(warehouse_id)
        .bind(warehouse_id)
        .fetch_all(pool).await?;
    Ok(schedules)
}

pub async fn find_all_storages_for_warehouse(warehouse_id: i64, conn: &SqlitePool) -> Result<Vec<Storage>, DbError> {
    let warehouses = query_as("SELECT * FROM storage_space WHERE warehouse_id=?")
    .bind(warehouse_id)
    .fetch_all(conn).await?;
    Ok(warehouses)
}

pub async fn find_storage(warehouse_id: i64, id: i64, conn: &SqlitePool) -> Result<Storage, DbError> {
    let warehouses = query_as("SELECT * FROM storage_space WHERE warehouse_id=? AND id=?")
    .bind(warehouse_id)
    .bind(id)
    .fetch_one(conn).await?;
    Ok(warehouses)
}


pub async fn save_storage(user: &AuthenticatedUser, warehouse_id: i64, storage: &Storage, pool: &SqlitePool) -> IdResult {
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
    Ok(result.last_insert_rowid())
}

pub async fn update_storage(user: &AuthenticatedUser, warehouse_id: i64, id: i64, storage: &Storage, pool: &SqlitePool) -> IdResult {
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
    Ok(result.last_insert_rowid() as i64)
}

pub async fn update_pin(user: &AuthenticatedUser, worker_id: &i64, pin: &WorkerPin, pool: &SqlitePool) -> IdResult {
    let result = query("UPDATE workers SET badge_pin = ?, updated_by = ? WHERE id = ? AND badge_code = ?") 
        .bind(&pin.badge_pin)
        .bind(&user.user_id)
        .bind(&worker_id)
        .bind(&pin.badge_code)
        .execute(pool).await?;
    Ok(result.rows_affected() as i64)
}
