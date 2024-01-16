use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;
use derive_more::Into;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct WarehouseSummary {
    pub id: u64,
    pub name: String,
    pub address: String,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<u64>,
    pub updated_by: Option<u64>,
    pub active: Option<bool>,
    pub address_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    pub id: Option<u64>,
    pub name: String,
    pub space_type: String,
    pub scan_code: String,
    pub warehouse_id: u64,
    pub shelf_width: Option<f32>,
    pub shelf_height: Option<f32>,
    pub shelf_depth: Option<f32>,
    pub temperture: Option<f32>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<u64>,
    pub updated_by: Option<u64>,
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Worker {
    pub id: Option<u64>,
    pub user_id: u64,
    pub phone_number: Option<String>,
    pub address_id: Option<u64>,
    /// Default shift number for the worker (1 = morning, 2 = swing, 3 = overnite)
    pub default_shift_number: i32,     
    pub default_warehouse_id: u64,
    /// Comma-separated list of skills (e.g. forklift, pallet jack, etc)
    pub skills: String,         // TODO: add skill table, 
    /// Badge (QR) code for the worker
    pub badge_code: Option<String>,
    /// Badge paired to QR code
    pub badge_pin: Option<String>,
    /// METADATA: Created at timestamp
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Updated at timestamp
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Created by user id
    pub created_by: Option<u64>,
    /// METADATA: Updated by user id
    pub updated_by: Option<u64>,
    /// METADATA: Active flag
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct WorkerPin {
    pub badge_code: String,
    pub badge_pin: String,    
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct WorkerSummary {
    pub id: u64,
    pub user_id: u64,
    pub username: String,
    pub email_address: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub role: Option<String>,
    pub phone_number: Option<String>,
    pub default_shift_number: i32,     // TODO: add shift table, FORNOW: 1 = 8am-4pm, 2 = 4pm-12am, 3 = 12am-8am
    pub shift: String,
    pub default_warehouse_id: u64,
    pub warehouse: String,
    pub skills: String,         // TODO: add skill table, FORNOW: forklift, pallet jack, etc
    /// Badge (QR) code for the worker
    pub badge_code: Option<String>,
    /// Badge paired to QR code
    pub badge_pin: Option<String>,    
    pub address_id: Option<u64>,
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
    pub created_by: Option<u64>,
    /// METADATA: Updated by user id
    pub updated_by: Option<u64>,
    /// METADATA: Active flag
    pub active: Option<bool>,
}


/// The schedule for each worker
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, Into)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: Option<u64>,
    /// The warehouse id
    pub warehouse_id: u64,
    /// YYYY-MM-DD-ShiftNumber
    pub shift_id: String,
    /// The worker id
    pub worker_id: u64,
    /// Optional start date - otherwise use the shift-ids start date and default shift start time
    pub start_date: Option<chrono::DateTime<chrono::Utc>>,
    /// Optional end date - otherwise use the shift-ids end date and default shift end time
    pub end_date: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Created at timestamp
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Updated at timestamp
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    /// METADATA: Created by user id
    pub created_by: Option<u64>,
    /// METADATA: Updated by user id
    pub updated_by: Option<u64>,
    /// METADATA: Active flag
    pub active: Option<bool>,
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Warehouse {
    pub id: Option<u64>,
    pub name: String,
    // pub address_id: Option<u64>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<u64>,
    pub updated_by: Option<u64>,
    pub active: Option<bool>,
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Dock {
    pub id: u64,
    pub name: String,
    pub warehouse_id: u64,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<u64>,
    pub updated_by: Option<u64>,
    pub active: Option<bool>,
}



