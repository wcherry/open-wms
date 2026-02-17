use serde::{self, Deserialize, Serialize};
use utoipa::ToSchema;

use derive_more::From;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct TimesheetDto {
    pub user_id: i64,
    pub username: String,
    pub full_name: String,
    pub normal_time_worked: i32,
    pub overtime_worked: i32,
    pub total_time_hours: f32,
    pub days: Vec<TimesheetDayDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct TimesheetDayDto {
    pub punch_times: Vec<PunchTimeDto>,
    pub date: chrono::NaiveDate,
    pub normal_time_worked: i32,
    pub overtime_worked: i32,
    pub total_time_hours: f32,
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct PunchTimeDto {
    pub id: i64,
    pub clock_in_time: chrono::NaiveTime,
    pub clock_out_time: Option<chrono::NaiveTime>,
    pub time_worked: i32,
}