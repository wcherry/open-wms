use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

/// Address and contact information for a customer/vendor and/or warehouse
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Address {
    pub id: Option<i64>,
    pub street1: String,
    pub street2: Option<String>,
    pub city: String,
    pub state: String,
    pub region: Option<String>,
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
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
}

/// Transport carrier
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Carrier {
    pub id: Option<i64>,
    pub name: String,
    pub address_id: Option<i64>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LotItem {
    #[serde(rename = "ignore")]
    pub id: Option<i64>,
    pub lot_id: i64,
    pub item_id: i64,
    pub warehouse_id: Option<i64>,
    pub sku: String,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    pub item_qty: i64,
    pub scan_code: Option<String>,
    pub pallet_id: i64,
    pub storage_id: Option<i64>,
    pub prefered_warehouse_id: Option<i64>,
    pub name: String,
    pub default_uom: Option<String>,
    pub safety_stock_qty: Option<i32>,
    pub saftey_stock_reorder_qty: Option<i32>,
    pub prefered_vendor_id: Option<i64>,
    pub default_uom_weight: Option<f32>,
    pub default_uom_height: Option<f32>,
    pub default_uom_width: Option<f32>,
    pub default_uom_depth: Option<f32>,
    pub temperture_max: Option<f32>,
    pub temperture_min: Option<f32>,
    pub image_id: Option<String>,
}


/// The schedule for each load
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleLoad {
    pub id: Option<i64>,
    /// The worker's shift assignment (`shift_workers.id`)
    pub shift_worker_id: i64,
    /// The load od
    pub load_id: i64,
    /// The scheduled start date and time when the load will start being unloaded
    pub start_date: chrono::DateTime<chrono::Utc>,
    /// The expected end date and time when the unloading will be completed
    pub end_date: chrono::DateTime<chrono::Utc>,
}

impl ScheduleLoad {
    pub fn new(shift_worker_id: i64, load_id: i64, start_date: chrono::DateTime<chrono::Utc>, end_date: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            id: None,
            shift_worker_id,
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
    pub id: Option<i64>,
    /// The worker's shift assignment (`shift_workers.id`)
    pub shift_worker_id: i64,
    /// The load od
    pub load_id: i64,
    /// The pallet id
    pub pallet_id: i64,
    /// The starting location for loading/ending location for unloading of the pallet
    pub storage_id: i64,
    /// The ending location for loading/starting location for unloading of the pallet
    pub dock_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub id: Option<i64>,
    pub warehouse_id: i64,  // 0 means company-wide
    pub name: String,
    pub value: String,
}
