use crate::{auth::jwt_auth::AuthenticatedUser, common::{DbError, AppState}, workers::Timeclock};
use actix_rt::time;
use actix_web::cookie::time::Time;
use chrono::{NaiveDate, Weekday};
use chrono::Datelike;
use log::as_debug;
use sqlx::{query, query_as, MySqlPool};

use super::{domain::{MobileWorker, MobileShift}, dto::{MobilePunchTimeDto, MobileTimecardDto}};

pub async fn find_worker_info(user_id: u64, pool: &MySqlPool) -> Result<MobileWorker, DbError> {
    let worker = query_as("SELECT 
    w.id AS worker_id, user_id, role, username, first_name, last_name, 
    email_address, ws.clock_in, ws.clock_out, s.start_time as shift_start, 
    s.end_time as shift_end, s.id AS next_or_current_shift_id, null AS allowed_early_clock_in_min,
    w.default_warehouse_id
    FROM 
        workers w 
        left JOIN worker_shifts ws ON ws.worker_id = w.id 
        left JOIN shifts s ON ws.shift_id = s.id 
        join users u on w.user_id = u.id 
    WHERE 
        user_id = ?
    ORDER BY 
    	shift_start
	LIMIT 1")
        .bind(user_id)
        .fetch_one(pool).await?;
    Ok(worker)
}

async fn clock_in(user_id: u64, shift_id: u64, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query!("UPDATE worker_shifts ws
    JOIN workers w ON w.id = ws.worker_id 
    SET ws.clock_in = ?, ws.updated_by = ? WHERE w.user_id = ? AND ws.shift_id = ?;
    ", Some(chrono::Utc::now()), user_id, user_id, shift_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

async fn clock_out(user_id: u64, shift_id: u64, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query!("UPDATE worker_shifts ws
    JOIN workers w ON w.id = ws.worker_id 
    SET ws.clock_out = ?, ws.updated_by = ? WHERE w.user_id = ? AND ws.shift_id = ?;
    ", Some(chrono::Utc::now()), user_id, user_id, shift_id)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

pub async fn update_worker_timecard(user: &AuthenticatedUser, direction: &String, app_state: &AppState) -> Result<u64, DbError> {
    let pool = &app_state.pool;
    // get user's current shift
    let worker = find_worker_info(user.user_id, pool).await?;
    let mut result: u64 = 0;

    if worker.next_or_current_shift_id.is_none() {
        return Err(DbError::from("No shift found for user".to_string()));
    }

    if direction == "IN" {
        if worker.is_clocked_in() {
            return Err(DbError::from("User is already clocked in".to_string()));
        }
        if worker.shift_start.unwrap() < chrono::Utc::now() - chrono::Duration::minutes(app_state.get_setting_as_i64_or_default(worker.default_warehouse_id, "max_early_clock_in_min", 15)) {
            return Err(DbError::from("Shift has not started yet".to_string()));
        }
        result = clock_in(user.user_id, worker.next_or_current_shift_id.unwrap(), pool).await?;
    } else if direction == "OUT" {
        if !worker.is_clocked_in() {
            return Err(DbError::from("User is already clocked out".to_string()));
        }
        if worker.shift_end.unwrap() < chrono::Utc::now() - chrono::Duration::minutes(app_state.get_setting_as_i64_or_default(worker.default_warehouse_id,"max_early_clock_in_min", 15)) {
            return Err(DbError::from("Clock-out time is too early".to_string()));
        }
        result = clock_out(user.user_id, worker.next_or_current_shift_id.unwrap(), pool).await?;
    }

    Ok(result)
}

pub async fn find_worker_shifts(user_id: u64, max_days: i64, pool: &MySqlPool) -> Result<Vec<MobileShift>, DbError> {
    let worker = query_as("SELECT s.* FROM worker_shifts ws JOIN shifts s ON s.id = ws.shift_id JOIN workers w ON ws.worker_id = w.id WHERE w.user_id = ?  AND s.start_time between now() - INTERVAL 8 HOUR AND now() + INTERVAL ? DAY ORDER BY s.start_time ASC")
        .bind(user_id)
        .bind(max_days)
        .fetch_all(pool).await?;
    Ok(worker)
}

pub async fn find_worker_timecard(user_id: u64, start_date: NaiveDate, end_date: NaiveDate, pool: &MySqlPool) -> Result<Vec<Timeclock>, DbError> {
    let timeclocks = query_as("SELECT * FROM timeclock t WHERE user_id = ? AND clock_in BETWEEN ? AND ?")
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(pool).await?;
    Ok(timeclocks)
}

pub fn convert_timeclocks_to_timecard(timeclocks: Vec<Timeclock>) -> MobileTimecardDto {
    MobileTimecardDto{
        monday: map_timeclocks_to_punch(0, &timeclocks),
        tuesday: map_timeclocks_to_punch(1, &timeclocks),
        wenesday: map_timeclocks_to_punch(2, &timeclocks),
        thursday: map_timeclocks_to_punch(3, &timeclocks),
        friday: map_timeclocks_to_punch(4, &timeclocks),
        saturday: map_timeclocks_to_punch(5, &timeclocks),
        sunday: map_timeclocks_to_punch(6, &timeclocks),
        normal_hours: 0.0,
        overtime_hours: 0.0,
    }
}

pub fn map_timeclocks_to_punch(i: u32, timeclocks: &Vec<Timeclock>) -> Vec<MobilePunchTimeDto> {
    // let punches: Vec<Timeclock> = timeclocks.iter().filter(|t| t.date.weekday().num_days_from_monday() == i).map(|t| t).collect();
    // punches.into_iter().map(|it| MobilePunchTimeDto{clock_in: it.clock_in_time, clock_out: it.clock_out_time, hours: it.time_worked as f32 / 60.0}).collect()
    Vec::new()
}