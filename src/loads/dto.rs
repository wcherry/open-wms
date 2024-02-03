use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

use derive_more::From;

use super::Load;
use super::domain::{Lot, Pallet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct LoadDto {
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
    pub id: Option<u64>,
    pub status: Option<String>,
    pub warehouse_id: Option<u64>,
    pub sku: String,
    pub item_best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    pub item_qty: u64,
    pub scan_code: Option<String>,
    pub pallet_id: Option<u64>,
    pub storage_id: Option<u64>,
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
        }
    }
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PalletDto {
    pub id: Option<u64>,
    pub scan_code: String,
    pub lots: Vec<LotDto>,
    pub warehouse_id: Option<u64>,
    pub load_id: Option<u64>,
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
    pub pallets: Vec<PalletDto>,
}
