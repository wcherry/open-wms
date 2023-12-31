use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

use crate::model::{Lot, Load, Pallet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PalletDto {
    pub id: Option<u64>,
    pub scan_code: String,
    pub lots: Vec<Lot>,
    pub warehouse_id: Option<u64>,
    pub load_id: Option<u64>,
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
    pub load: Load,
    pub pallets: Vec<PalletDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateResponse {
    pub id: u64,
    pub message: String,
}


