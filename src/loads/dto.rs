use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

use derive_more::From;

use super::Load;
use super::domain::{Lot, Pallet};

/// Data Transfer Object for Load
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct LoadDto {
    /// The unique identifier for the load
    pub id: Option<i64>,
    #[serde(rename = "type")]
    pub load_type: String,
    /// The status of the load (see `LoadStatus`). Ignored on create: new loads are `SCHEDULED`.
    #[serde(default)]
    pub status: String,
    /// The warehouse id where the load is to be delivered or picked up
    pub warehouse_id: i64,
    /// The customer address id where the load is to be delivered or picked up
    pub customer_address_id: Option<i64>,
    /// The dock id where the load is to be delivered or picked up
    pub dock_id: Option<i64>,
    /// Customer specified reference number for the load, not guaranteed to be unique
    #[serde(default)]
    pub reference_number: String,
    /// When the load is expected to be delivered
    pub expected_delivery: chrono::DateTime<chrono::Utc>,
    /// When the load was actually delivered
    pub actual_delivery: Option<chrono::DateTime<chrono::Utc>>,
    pub number_of_pallets: Option<i64>,
    /// The carrier company (`companies.is_carrier`) bringing or taking the load
    #[serde(default)]
    pub carrier_company_id: Option<i64>,
    /// The vendor company (`companies.is_vendor`) sending a receiving load; its receipt report goes to it (design.md §19.2)
    #[serde(default)]
    pub vendor_company_id: Option<i64>,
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

impl Into <Load> for LoadDto {
    fn into(self) -> Load {
        Load {
            id: self.id,
            load_type: self.load_type,
            status: self.status,
            warehouse_id: self.warehouse_id,
            customer_address_id: self.customer_address_id,
            dock_id: self.dock_id,
            reference_number: self.reference_number,
            expected_delivery: self.expected_delivery,
            actual_delivery: self.actual_delivery,
            number_of_pallets: self.number_of_pallets,
            carrier_company_id: self.carrier_company_id,
            carrier_name: None,
            vendor_company_id: self.vendor_company_id,
            vendor_name: None,
            completed_at: None,
            dock_name: None,
            next_statuses: vec![],
            created_at: self.created_at,
            updated_at: self.updated_at,
            created_by: self.created_by,
            updated_by: self.updated_by,
            active: self.active,
        }
    }
}

// impl From<Load> for LoadDto {
//     fn from(load: Load) -> Self {
//         LoadDto {
//             id: load.id,
//             load_type: load.load_type,
//             status: load.status,
//             warehouse_id: load.warehouse_id,
//             customer_address_id: load.customer_address_id,
//             dock_id: load.dock_id,
//             reference_number: load.reference_number,
//             expected_delivery: load.expected_delivery,
//             actual_delivery: load.actual_delivery,
//             number_of_pallets: load.number_of_pallets,
//             created_at: load.created_at,
//             updated_at: load.updated_at,
//             created_by: load.created_by,
//             updated_by: load.updated_by,
//             active: load.active,
//         }
//     }
// }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LotDto {
    /// Always set in a response (design.md §24.4)
    #[schema(value_type = i64)]
    pub id: Option<i64>,
    pub status: Option<String>,
    pub warehouse_id: Option<i64>,
    /// May be left empty when `gtin` is given
    #[serde(default)]
    pub sku: String,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    /// In `uom`, or the base unit; stored in the base unit
    pub item_qty: i64,
    /// A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gtin: Option<String>,
    /// The unit the quantity is in (e.g. CS); absent means the item's base unit
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uom: Option<String>,
    /// The quantity in the item's units, e.g. "3 CS + 4 EA" (responses only)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qty_display: Option<String>,
    pub scan_code: Option<String>,
    pub pallet_id: Option<i64>,
    pub storage_id: Option<i64>,
    /// What one base unit cost (design.md §16.10); absent means the item's standard cost
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_cost: Option<f64>,
    /// Why the lot is on hold, if it is (responses only; design.md §16.4)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holds: Option<Vec<String>>,
}

impl Into<Lot> for LotDto {
    fn into(self) -> Lot {
        Lot {
            id: self.id,
            status: self.status.unwrap_or("INCOMING".to_string()),
            warehouse_id: self.warehouse_id,
            sku: self.sku,
            item_best_by_date: self.item_best_by_date,
            item_qty: self.item_qty,
            scan_code: self.scan_code,
            pallet_id: self.pallet_id.unwrap_or_default(),
            storage_id: self.storage_id,
        }
    }
}

impl From<&Lot> for LotDto {
    fn from(lot: &Lot) -> Self {
        LotDto {
            id: lot.id,
            status: Some(lot.status.clone()),
            warehouse_id: lot.warehouse_id,
            sku: lot.sku.clone(),
            item_best_by_date: lot.item_best_by_date,
            item_qty: lot.item_qty,
            scan_code: lot.scan_code.clone(),
            pallet_id: Some(lot.pallet_id),
            storage_id: lot.storage_id,
            gtin: None,
            uom: None,
            qty_display: None,
            unit_cost: None,
            holds: None,
        }
    }
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PalletDto {
    /// Always set in a response (design.md §24.4)
    #[schema(value_type = i64)]
    pub id: Option<i64>,
    pub scan_code: String,
    #[serde(default)]
    #[schema(required = true)]
    pub lots: Vec<LotDto>,
    pub warehouse_id: Option<i64>,
    pub load_id: Option<i64>,
}

impl PalletDto {
    pub fn add_lots(mut self, lots: Vec<LotDto>) -> Self{
        self.lots = lots.clone();
        self
    }
}

impl From<&Pallet> for PalletDto {
    fn from(pallet: &Pallet) -> Self {
        PalletDto {
            id: pallet.id,
            scan_code: pallet.scan_code.clone(),
            lots: vec![],
            warehouse_id: pallet.warehouse_id,
            load_id: pallet.load_id,
        }
    }
}

impl Into<Pallet> for PalletDto {
    fn into(self) -> Pallet {
        Pallet {
            id: self.id,
            scan_code: self.scan_code,
            warehouse_id: self.warehouse_id,
            load_id: self.load_id,
            created_at: None,
            updated_at: None,
            created_by: None,
            updated_by: None,
            active: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateLoadDto {
    pub load: LoadDto,
    /// A receiving load's pallets and their lots
    #[serde(default)]
    pub pallets: Vec<PalletDto>,
    /// What a shipping load must carry; its pallets are built by picking
    #[serde(default)]
    pub lines: Vec<LoadLineDto>,
}

/// One SKU and quantity a shipping load must carry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadLineDto {
    /// May be left empty when `gtin` is given
    #[serde(default)]
    pub sku: String,
    /// In `uom`, or the base unit; stored in the base unit
    pub qty: i64,
    /// A GTIN instead of (or as well as) the SKU: a case barcode gives the item and the case
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gtin: Option<String>,
    /// The unit the quantity is in (e.g. CS); absent means the item's base unit
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uom: Option<String>,
    /// The order line this load line ships (set by order planning, not by the API)
    #[serde(skip)]
    pub order_line_id: Option<i64>,
}

/// Moves a load to another status.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadStatusDto {
    /// SCHEDULED, IN_TRANSIT, PICKING, AT_DOCK, UNLOADING, LOADING, COMPLETED or CANCELLED
    pub status: String,
}
#[derive(Debug, Clone, Serialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateLoadResponseDto {
    pub id: i64,
    pub dock_id: Option<i64>,
    pub message: String,
}
