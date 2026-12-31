use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;
use derive_more::Into;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct WarehouseSummary {
    pub id: i64,
    pub name: String,
    pub address: String,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
    pub address_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Worker {
    pub id: Option<i64>,
    pub user_id: i64,
    pub phone_number: Option<String>,
    pub address_id: Option<i64>,
    /// Default shift number for the worker (1 = morning, 2 = swing, 3 = overnite)
    pub default_shift_number: i32,     
    pub default_warehouse_id: i64,
    /// Comma-separated list of skills (e.g. forklift, pallet jack, etc)
    pub skills: String,         // TODO: add skill table, 
    /// METADATA: Created at timestamp
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Updated at timestamp
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Created by user id
    pub created_by: Option<i64>,
    /// METADATA: Updated by user id
    pub updated_by: Option<i64>,
    /// METADATA: Active flag
    pub active: Option<bool>,
}

/// A worker's own details (`PUT /api/workers/{id}`). Their name and email are the user account's.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkerUpdateDto {
    #[serde(default)]
    pub phone_number: Option<String>,
    pub default_warehouse_id: i64,
    /// 1 = morning, 2 = swing, 3 = overnight
    pub default_shift_number: i32,
    /// Comma-separated list of skills
    #[serde(default)]
    pub skills: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct WorkerPin {
    /// The worker's badge code (the QR code on their badge). Optional: a worker without a badge
    /// gets a new random code. If given, it must match the badge the worker already has.
    pub badge_code: Option<String>,
    /// 4 to 8 digits. Stored as an Argon2 hash.
    pub badge_pin: String,
    /// The id the mobile app shows in its Settings screen. Badge logins are accepted only from
    /// this device; registering again moves the badge to the new device.
    pub device_id: String,
}

/// The badge a worker was registered with.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BadgeRegistrationDto {
    pub id: i64,
    pub badge_code: String,
    pub device_id: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct WorkerSummary {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub email_address: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub role: Option<String>,
    pub phone_number: Option<String>,
    pub default_shift_number: i32,     // TODO: add shift table, FORNOW: 1 = 8am-4pm, 2 = 4pm-12am, 3 = 12am-8am
    pub shift: String,
    pub default_warehouse_id: i64,
    pub warehouse: String,
    pub skills: String,         // TODO: add skill table, FORNOW: forklift, pallet jack, etc
    /// Badge (QR) code for the worker
    pub badge_code: Option<String>,
    pub address_id: Option<i64>,
    pub street1: Option<String>,
    pub street2: Option<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub postal_code: Option<String>,
    /// METADATA: Created at timestamp
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Updated at timestamp
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Created by user id
    pub created_by: Option<i64>,
    /// METADATA: Updated by user id
    pub updated_by: Option<i64>,
    /// METADATA: Active flag
    pub active: Option<bool>,
}


/// The schedule for each worker
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, Into, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: Option<i64>,
    /// The warehouse id
    pub warehouse_id: i64,
    /// YYYY-MM-DD-ShiftNumber
    pub shift_id: String,
    /// The worker id
    pub worker_id: i64,
    /// Optional start date - otherwise use the shift-ids start date and default shift start time
    pub start_date: Option<chrono::DateTime<chrono::Utc>>,
    /// Optional end date - otherwise use the shift-ids end date and default shift end time
    pub end_date: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Created at timestamp
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Updated at timestamp
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Created by user id
    pub created_by: Option<i64>,
    /// METADATA: Updated by user id
    pub updated_by: Option<i64>,
    /// METADATA: Active flag
    pub active: Option<bool>,
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Warehouse {
    /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
    #[schema(value_type = i64)]
    pub id: Option<i64>,
    pub name: String,
    pub address_id: Option<i64>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Dock {
    pub id: i64,
    pub name: String,
    pub warehouse_id: i64,
    /// Where the dock is drawn on the warehouse map, in inches from the top-left corner
    #[sqlx(default)]
    pub map_x: Option<i64>,
    #[sqlx(default)]
    pub map_y: Option<i64>,
    #[sqlx(default)]
    pub map_width: Option<i64>,
    #[sqlx(default)]
    pub map_height: Option<i64>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
}



