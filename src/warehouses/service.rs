use crate::dto::AddressDto;
use crate::model::Address;
use crate::{auth::jwt_auth::AuthenticatedUser, common::IdResult};
use crate::common::DbError;
use chrono::NaiveDate;
use sqlx::{query, query_as, query_scalar, SqlitePool};
use crate::auth::service::hash_secret;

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

/// Why a worker can't be changed.
pub enum WorkerUpdateError {
    NoWorker,
    Invalid(String),
    Db(sqlx::Error),
}

impl From<sqlx::Error> for WorkerUpdateError {
    fn from(e: sqlx::Error) -> Self {
        WorkerUpdateError::Db(e)
    }
}

/// Changes an active worker's phone, warehouse, shift and skills (KI-123).
pub async fn update_worker(user: &AuthenticatedUser, id: i64, dto: &WorkerUpdateDto, pool: &SqlitePool) -> Result<(), WorkerUpdateError> {
    if !(1..=3).contains(&dto.default_shift_number) {
        return Err(WorkerUpdateError::Invalid("The shift is 1 (morning), 2 (swing) or 3 (overnight)".to_string()));
    }
    let phone = dto.phone_number.as_deref().map(str::trim).filter(|p| !p.is_empty());
    if phone.is_some_and(|p| p.chars().count() > 32) {
        return Err(WorkerUpdateError::Invalid("The phone number is up to 32 characters".to_string()));
    }
    let skills = dto.skills.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(",");
    if skills.chars().count() > 512 {
        return Err(WorkerUpdateError::Invalid("The skills are up to 512 characters".to_string()));
    }
    let warehouse: bool = query_scalar("SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ? AND active)").bind(dto.default_warehouse_id).fetch_one(pool).await?;
    if !warehouse {
        return Err(WorkerUpdateError::Invalid(format!("Unknown warehouse {}", dto.default_warehouse_id)));
    }
    let changed = query(
        "UPDATE workers SET phone_number = ?, default_warehouse_id = ?, default_shift_number = ?, skills = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ? AND active",
    )
    .bind(phone)
    .bind(dto.default_warehouse_id)
    .bind(dto.default_shift_number)
    .bind(skills)
    .bind(user.user_id)
    .bind(id)
    .execute(pool)
    .await?;
    if changed.rows_affected() == 0 {
        return Err(WorkerUpdateError::NoWorker);
    }
    Ok(())
}

/// A schedule row is one worker's active assignment to one shift (`shift_workers` joined to
/// `shifts`). Removed assignments are kept with `active = false` (timeclock rows refer to them).
const SCHEDULE_COLUMNS: &str = "sw.id, s.warehouse_id, s.shift_id, sw.worker_id,
        s.start_time AS start_date, s.end_time AS end_date,
        sw.created_at, sw.updated_at, sw.created_by, sw.updated_by, sw.active
    FROM shift_workers sw
    JOIN shifts s ON s.id = sw.shift_id";

pub async fn find_schedules_for_shift_id(
    shift_id: &String,
    pool: &SqlitePool,
) -> Result<Vec<Schedule>, DbError> {
    let sql = format!("SELECT {SCHEDULE_COLUMNS} WHERE sw.active AND s.active AND s.shift_id = ? ORDER BY sw.worker_id");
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
        WHERE sw.active AND s.active AND datetime(s.start_time) >= datetime(?) AND datetime(s.start_time) < datetime(?, '+1 day')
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

/// Registers a worker's badge on a device: one badge per worker, with a hashed PIN. Returns the
/// `user_devices` id and the badge code. Fails with a message for the client if the worker
/// doesn't exist or the input is invalid.
pub async fn update_pin(user: &AuthenticatedUser, worker_id: &i64, pin: &WorkerPin, pool: &SqlitePool) -> Result<(i64, String), BadgeError> {
    let badge_pin = pin.badge_pin.trim();
    if !(4..=8).contains(&badge_pin.len()) || !badge_pin.chars().all(|c| c.is_ascii_digit()) {
        return Err(BadgeError::Invalid("The PIN must be 4 to 8 digits".to_string()));
    }
    let device_id = pin.device_id.trim();
    if device_id.is_empty() || device_id.len() > 256 {
        return Err(BadgeError::Invalid("A device id is required".to_string()));
    }
    let requested_code = pin.badge_code.as_deref().map(str::trim).filter(|code| !code.is_empty());

    let mut tx = crate::db::begin_write(&pool).await?;
    let user_id: Option<i64> = query_scalar("SELECT user_id FROM workers WHERE id = ? AND active")
        .bind(worker_id)
        .fetch_optional(&mut *tx)
        .await?;
    let user_id = user_id.ok_or(BadgeError::NoWorker)?;

    let existing: Option<(i64, String)> = query_as(
        "SELECT id, badge_code FROM user_devices WHERE user_id = ? AND active ORDER BY id LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    let hash = hash_secret(badge_pin);

    let (id, badge_code) = match existing {
        Some((id, code)) => {
            if requested_code.is_some_and(|requested| requested != code) {
                return Err(BadgeError::Invalid("That badge code doesn't belong to this worker".to_string()));
            }
            query("UPDATE user_devices SET badge_pin = ?, device_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(&hash)
                .bind(device_id)
                .bind(user.user_id)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            crate::auth::sessions::revoke_user(&mut tx, user_id, crate::auth::sessions::reason::PIN_CHANGED).await?;
            // One badge per worker: retire any extra rows.
            query("UPDATE user_devices SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE user_id = ? AND active AND id <> ?")
                .bind(user.user_id)
                .bind(user_id)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            (id, code)
        }
        None => {
            let (id, code): (i64, String) = query_as(
                "INSERT INTO user_devices (user_id, badge_code, badge_pin, device_id, created_by, updated_by)
                 VALUES (?, COALESCE(?, lower(hex(randomblob(16)))), ?, ?, ?, ?)
                 RETURNING id, badge_code",
            )
            .bind(user_id)
            .bind(requested_code)
            .bind(&hash)
            .bind(device_id)
            .bind(user.user_id)
            .bind(user.user_id)
            .fetch_one(&mut *tx)
            .await?;
            (id, code)
        }
    };
    tx.commit().await?;
    Ok((id, badge_code))
}

/// Why a badge couldn't be registered.
#[derive(Debug)]
pub enum BadgeError {
    NoWorker,
    Invalid(String),
    Db(DbError),
}

impl From<sqlx::Error> for BadgeError {
    fn from(err: sqlx::Error) -> Self {
        BadgeError::Db(err.into())
    }
}
