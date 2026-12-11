use chrono::{DateTime, NaiveTime, Utc};
use serde::{Serialize, Deserialize};
use utoipa::ToSchema;
use sqlx::prelude::FromRow;

use super::PunchTimeDto;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Timeclock {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub full_name: String,
    pub date: DateTime<Utc>,
    pub clock_in_time: NaiveTime,
    pub clock_out_time: Option<NaiveTime>,
    pub time_worked: i32,
}

impl Into<PunchTimeDto> for &Timeclock {
    fn into(self) -> PunchTimeDto {
        PunchTimeDto {
            id: self.id,
            // date: self.date,
            clock_in_time: self.clock_in_time,
            clock_out_time: self.clock_out_time,
            time_worked: self.time_worked,
            // time_hours: self.time_worked as f32/60.0,
        }
    }
}
