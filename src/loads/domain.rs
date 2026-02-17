use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Pallet {
    pub id: Option<i64>,
    pub scan_code: String,
    pub load_id: Option<i64>,
    pub warehouse_id: Option<i64>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Load {
    pub id: Option<i64>,
    #[serde(rename = "type")]
    pub load_type: String,
    pub status: String,
    pub warehouse_id: i64,
    pub customer_address_id: Option<i64>,
    pub dock_id: Option<i64>,
    pub reference_number: String,
    pub expected_delivery: chrono::DateTime<chrono::Utc>,
    pub actual_delivery: Option<chrono::DateTime<chrono::Utc>>,
    pub number_of_pallets: Option<i64>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Lot {
    pub id: Option<i64>,
    pub status: String,
    pub warehouse_id: Option<i64>,
    pub sku: String,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    pub item_qty: i64,
    pub scan_code: Option<String>,
    pub pallet_id: i64,
    pub storage_id: Option<i64>,
}
