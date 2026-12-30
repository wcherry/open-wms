use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Pallet {
    /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
    #[schema(value_type = i64)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Load {
    /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
    #[schema(value_type = i64)]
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
    /// The carrier company bringing or taking the load
    #[sqlx(default)]
    pub carrier_company_id: Option<i64>,
    /// The carrier's name, for display
    #[sqlx(default)]
    pub carrier_name: Option<String>,
    /// The vendor sending a receiving load (design.md §19.2)
    #[sqlx(default)]
    pub vendor_company_id: Option<i64>,
    /// The vendor's name, for display
    #[sqlx(default)]
    pub vendor_name: Option<String>,
    /// When the load finished (status `COMPLETED`)
    #[sqlx(default)]
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    /// The dock's name, for display
    #[sqlx(default)]
    pub dock_name: Option<String>,
    /// The statuses the load can move to next (see `status.rs`); filled in by the service
    #[sqlx(skip)]
    #[serde(default)]
    pub next_statuses: Vec<String>,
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

impl Load {
    /// Fills in `next_statuses` from the current status.
    pub fn with_next_statuses(mut self) -> Self {
        self.next_statuses = match self.status.parse::<super::status::LoadStatus>() {
            Ok(status) => status.next(&self.load_type).into_iter().map(|s| s.as_str().to_string()).collect(),
            Err(_) => vec![],
        };
        self
    }
}

/// `lots.status` values. A lot is `INCOMING` on an inbound load, `RECEIVED` once its pallet is
/// unloaded, `STORED` once put away, `PICKED` onto an outbound pallet, then `SHIPPED`.
pub mod lot_status {
    pub const INCOMING: &str = "INCOMING";
    pub const RECEIVED: &str = "RECEIVED";
    pub const STORED: &str = "STORED";
    pub const PICKED: &str = "PICKED";
    pub const SHIPPED: &str = "SHIPPED";
    /// Disposed of because it expired (an exception resolve action).
    pub const EXPIRED: &str = "EXPIRED";
    /// A cycle count found none left.
    pub const REMOVED: &str = "REMOVED";
    /// Statuses that are no longer stock: inventory leaves them out.
    /// SQL for `status NOT IN (gone statuses)`.
    pub const IN_STOCK_SQL: &str = "status NOT IN ('SHIPPED', 'EXPIRED', 'REMOVED')";
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Lot {
    /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
    #[schema(value_type = i64)]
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
