use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MobileWorker {
    pub worker_id: i64,
    pub user_id: i64,
    pub default_warehouse_id: i64,
    pub role: String,
    pub username: String,
    pub first_name: String,
    pub last_name: String,
    pub email_address: String,
    pub next_or_current_shift_id: Option<i64>,
    pub allowed_early_clock_in_min: Option<i32>,
    pub clock_in: Option<DateTime<Utc>>,
    pub clock_out: Option<DateTime<Utc>>,
    pub shift_start: Option<DateTime<Utc>>,
    pub shift_end: Option<DateTime<Utc>>,
}

impl MobileWorker {
    pub fn is_clocked_in(&self) -> bool {
        self.clock_in.is_some() && self.clock_out.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MobileShift {
    pub id: i64,
    pub warehouse_id: i64,
    pub shift_number: i32,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub created_by: i64,
    pub updated_by: i64,
    pub active: bool,
}
