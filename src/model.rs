use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

/// Address and contact information for a customer/vendor and/or warehouse
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Address {
    pub id: Option<u64>,
    pub street1: String,
    pub street2: String,
    pub city: String,
    pub state: String,
    pub region: String,
    pub country: String,
    pub postal_code: String,
    pub latitude: Option<f32>,
    pub longitude: Option<f32>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub contact_fax: Option<String>,
    pub contact_url: Option<String>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<u64>,
    pub updated_by: Option<u64>,
    pub active: Option<bool>,
}

/// Transport carrier
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Carrier {
    pub id: Option<u64>,
    pub name: String,
    pub address_id: Option<u64>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<u64>,
    pub updated_by: Option<u64>,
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
pub struct Load {
    pub id: Option<u64>,
    #[serde(rename = "type")]
    pub load_type: String,
    pub status: String,
    pub warehouse_id: u64,
    pub customer_address_id: Option<u64>,
    pub dock_id: Option<u64>,
    pub reference_number: String,
    pub expected_delivery: chrono::DateTime<chrono::Utc>,
    pub actual_delivery: Option<chrono::DateTime<chrono::Utc>>,
    pub number_of_pallets: Option<i64>,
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

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Exception {
    pub id: Option<u64>,
    pub status: String,
    pub message: String,
    pub warehouse_id: u64,
    pub level: i32,
    pub code: i32,
    pub ref_id: Option<u64>,
    /// METADATA: Created at timestamp
    #[serde(rename = "timestamp")]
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

impl Exception {
    pub fn new(message: String, warehouse_id: u64, level: i32, code: i32, ref_id: u64) -> Self {
        Self {
            id: None,
            status: String::from("NEW"),
            level,
            code,
            ref_id: Some(ref_id),
            message,
            warehouse_id,
            created_at: None,
            updated_at: None,
            created_by: Some(0),
            updated_by: Some(0),
            active: Some(true),
        }
    }
}

impl PartialEq for Exception {
    fn eq(&self, other: &Self) -> bool {
        self.warehouse_id == other.warehouse_id
            && self.level == other.level
            && self.code == other.code
            && self.ref_id == other.ref_id
            && (self.active.unwrap_or(true) == other.active.unwrap_or(true))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAction {
    pub text: String,
    pub action_id: i32,
    pub ref_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveActionResponse {
    pub action_id: i32,
    pub ref_id: u64,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: u64,
    pub username: String,
    pub password: Option<String>,
    pub email_address: String,
    pub role: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Pallet {
    pub id: Option<u64>,
    pub scan_code: String,
    pub load_id: Option<u64>,
    pub warehouse_id: Option<u64>,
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
pub struct Lot {
    pub id: Option<u64>,
    pub warehouse_id: Option<u64>,
    pub sku: String,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    pub item_qty: u64,
    pub scan_code: Option<String>,
    pub pallet_id: u64,
    pub storage_id: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: Option<u64>,
    pub prefered_warehouse_id: Option<u64>,
    pub sku: String,
    pub name: String,
    pub default_uom: Option<String>,
    pub safety_stock_qty: Option<i32>,
    pub saftey_stock_reorder_qty: Option<i32>,
    pub prefered_vendor_id: Option<u64>,
    pub default_uom_weight: Option<f32>,
    pub default_uom_height: Option<f32>,
    pub default_uom_width: Option<f32>,
    pub default_uom_depth: Option<f32>,
    pub temperture_max: Option<f32>,
    pub temperture_min: Option<f32>,
    pub image_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummary {
    pub id: u64,
    pub prefered_warehouse_id: Option<u64>,
    pub sku: String,
    pub name: String,
    pub default_uom: Option<String>,
    pub safety_stock_qty: Option<i32>,
    pub saftey_stock_reorder_qty: Option<i32>,
    pub prefered_vendor_id: Option<u64>,
    pub default_uom_weight: Option<f32>,
    pub default_uom_height: Option<f32>,
    pub default_uom_width: Option<f32>,
    pub default_uom_depth: Option<f32>,
    pub temperture_max: Option<f32>,
    pub temperture_min: Option<f32>,
    pub image_id: Option<String>,
    pub item_qty: i32,
    pub num_of_lots: i32,
    pub best_by_date: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LotItem {
    #[serde(rename = "ignore")]
    pub id: Option<u64>,
    pub lot_id: u64,
    pub item_id: u64,
    pub warehouse_id: Option<u64>,
    pub sku: String,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    pub item_qty: u64,
    pub scan_code: Option<String>,
    pub pallet_id: u64,
    pub storage_id: Option<u64>,
    pub prefered_warehouse_id: Option<u64>,
    pub name: String,
    pub default_uom: Option<String>,
    pub safety_stock_qty: Option<i32>,
    pub saftey_stock_reorder_qty: Option<i32>,
    pub prefered_vendor_id: Option<u64>,
    pub default_uom_weight: Option<f32>,
    pub default_uom_height: Option<f32>,
    pub default_uom_width: Option<f32>,
    pub default_uom_depth: Option<f32>,
    pub temperture_max: Option<f32>,
    pub temperture_min: Option<f32>,
    pub image_id: Option<String>,
}

/// The schedule for each worker
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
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

/// The schedule for each load
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleLoad {
    pub id: Option<u64>,
    /// The schedule id
    pub schedule_id: u64,
    /// The load od
    pub load_id: u64,
    /// The scheduled start date and time when the load will start being unloaded
    pub start_date: chrono::DateTime<chrono::Utc>,
    /// The expected end date and time when the unloading will be completed
    pub end_date: chrono::DateTime<chrono::Utc>,
}

impl ScheduleLoad {
    pub fn new(schedule_id: u64, load_id: u64, start_date: chrono::DateTime<chrono::Utc>, end_date: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            id: None,
            schedule_id,
            load_id,
            start_date,
            end_date,
        }
    }
}

/// The schedule for each pallet
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SchedulePallet {
    pub id: Option<u64>,
    /// The schedule id
    pub schedule_id: u64,
    /// The load od
    pub load_id: u64,
    /// The pallet id
    pub pallet_id: u64,
    /// The starting location for loading/ending location for unloading of the pallet
    pub storage_id: u64,
    /// The ending location for loading/starting location for unloading of the pallet
    pub dock_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub id: Option<u64>,
    pub warehouse_id: Option<u64>,  // None means global
    pub name: String,
    pub value: String,
}
