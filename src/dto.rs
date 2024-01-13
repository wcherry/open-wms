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
pub struct CreateResponseDto {
    /// The id of the created resource
    pub id: u64,
    /// A user friendly message to display to the user
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateWarehouseDto {
    /// The name of the warehouse to be created
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BadgeSignInDto {
    pub scan_code : String,
    pub pin: String,
    pub device_id: String,
    pub latitude: f64,
    pub longitude: f64,
}