use std::cmp::{min, max};

use chrono::NaiveDate;
use chrono::Duration;
use itertools::Itertools;
use sqlx::{query_as, SqlitePool};

use crate::common::bucket;
use crate::common::bucket_map;

use super::Timeclock;
use super::TimesheetDayDto;
use super::TimesheetDto;

/// Closed punches of every user that start in the week beginning `start_week_day`.
pub async fn find_all_timeclocks(start_week_day: NaiveDate, pool: &SqlitePool) -> Result<Vec<Timeclock>, sqlx::Error> {
    find_timeclocks(None, start_week_day, start_week_day + Duration::days(7), false, pool).await
}

/// Punches that start on or after `start` and before `end`, for one user or (`None`) everyone,
/// ordered by user and time. Open punches (no clock-out yet) are included only when
/// `include_open` is set; they count 0 minutes worked.
pub async fn find_timeclocks(
    user_id: Option<i64>,
    start: NaiveDate,
    end: NaiveDate,
    include_open: bool,
    pool: &SqlitePool,
) -> Result<Vec<Timeclock>, sqlx::Error> {
    query_as("SELECT
            t.id,
            t.user_id,
            u.username,
            u.last_name || ', ' || u.first_name AS full_name,
            datetime(date(t.clock_in)) AS date,
            time(t.clock_in) AS clock_in_time,
            time(t.clock_out) AS clock_out_time,
            CAST(COALESCE(ROUND((julianday(t.clock_out) - julianday(t.clock_in)) * 1440), 0) AS INTEGER) AS time_worked
        FROM timeclock t
        JOIN users u ON t.user_id = u.id
        WHERE (? IS NULL OR t.user_id = ?)
          AND (? OR t.clock_out IS NOT NULL)
          AND datetime(t.clock_in) >= datetime(?)
          AND datetime(t.clock_in) < datetime(?)
        ORDER BY t.user_id ASC, datetime(t.clock_in) ASC")
        .bind(user_id)
        .bind(user_id)
        .bind(include_open)
        .bind(start)
        .bind(end)
        .fetch_all(pool)
        .await
}

// Group each user separately, group each of their days and sum their time worked

pub fn convert_to_timesheets(timeclocks: Vec<Timeclock>) -> Vec<TimesheetDto> {
    let mut time_sheets: Vec<TimesheetDto> = Vec::new();
    
    let users_clocks = bucket(timeclocks, |timeclock| timeclock.user_id);
    
    for user_clock in users_clocks {
        let time_sheet = convert_user_punches(user_clock);
        time_sheets.push(time_sheet);
    }
    time_sheets.sort_by(|a, b| a.username.cmp(&b.username));
    time_sheets
}


pub fn convert_user_punches(timeclocks: Vec<Timeclock>) -> TimesheetDto {
    let user_info = (&timeclocks).first().unwrap();

    let mut sheet = TimesheetDto {
        user_id: user_info.user_id,
        username: user_info.username.clone(),
        full_name: user_info.full_name.clone(),
        normal_time_worked: 0,
        overtime_worked: 0,
        total_time_hours: 0.0,
        days: Vec::new(),
    };


    // split the the timeclocks into days
    let map = bucket_map(timeclocks, |timeclock| timeclock.date);

    let dates = map.keys().sorted();
    for date in dates {
        let day_clocks = map.get(date).unwrap();
        let mut day = TimesheetDayDto {
            punch_times: Vec::new(),
            date: date.naive_utc().into(),
            normal_time_worked: 0,
            overtime_worked: 0,
            total_time_hours: 0.0,
        }; 
        day.punch_times = day_clocks.iter().map(|punch| punch.into()).collect();
        let total_day_time_worked = day.punch_times.iter().map(|punch| punch.time_worked).sum();
        day.normal_time_worked = min(480, total_day_time_worked);
        day.overtime_worked = max(0, total_day_time_worked - 480);
        day.total_time_hours = total_day_time_worked as f32 / 60.0;
        sheet.normal_time_worked += day.normal_time_worked;
        sheet.overtime_worked += day.overtime_worked;
        sheet.days.push(day);
    }

    sheet.total_time_hours = (sheet.normal_time_worked + sheet.overtime_worked) as f32 / 60.0;
    return sheet;
}
