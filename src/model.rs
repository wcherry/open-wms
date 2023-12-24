use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Warehouse {
    pub id: Option<u64>,
    pub name: String,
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
    pub warehouse_id: Option<u64>,
    pub customer_address_id: Option<u64>,
    pub dock: String,
    pub reference_number: String,
    pub expected_delivery: Option<chrono::DateTime<chrono::Utc>>,
    pub actual_delivery: Option<chrono::DateTime<chrono::Utc>>,
    pub number_of_pallets: Option<i64>,
    // METADATA
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<u64>,
    pub updated_by: Option<u64>,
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
    #[serde(rename = "timestamp")]
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<u64>,
    pub updated_by: Option<u64>,
    pub active: bool,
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
            active: true,
        }
    }
}

impl PartialEq for Exception {
    fn eq(&self, other: &Self) -> bool {
        self.warehouse_id == other.warehouse_id
            && self.level == other.level
            && self.code == other.code
            && self.ref_id == other.ref_id
            && self.active
            && other.active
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
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub id: u64,
    pub name: String,
    pub password: String,
    pub email_address: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub created_by: u64,
    pub updated_by: u64,
    pub active: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateLoad {
    pub load: Load,
    pub pallets: Vec<Pallet>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Pallet {
    pub scan_code: String,
    pub lots: Vec<Lot>,
    pub warehouse_id: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Lot {
    pub id: Option<u64>,
    pub warehouse_id: Option<u64>,
    pub item_code: u64,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    pub item_qty: u64,
    pub scan_code: Option<String>,
    pub pallet_id: Option<u64>,
    pub shelf_space_id: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Item {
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
    pub item_code: u64,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    pub item_qty: u64,
    pub scan_code: Option<String>,
    pub pallet_id: u64,
    pub shelf_space_id: Option<u64>,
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

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateLoadResp {
    pub id: u64,
    pub message: String,
}
