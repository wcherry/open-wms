use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

use derive_more::From;

use crate::dto::AddressDto;

use super::{Schedule, Warehouse};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct WarehouseDto {
    /// Always set on a stored row: the schema says so, for the clients (design.md §24.4)
    #[schema(value_type = i64)]
    pub id: Option<i64>,
    pub name: String,
    #[serde(skip_serializing)]
    pub address_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<AddressDto>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
}

impl From<&Warehouse> for WarehouseDto {
    fn from(warehouse: &Warehouse) -> Self {
        WarehouseDto {
            id: warehouse.id,
            name: warehouse.name.clone(),
            address_id: warehouse.address_id,
            address: None,
            created_at: warehouse.created_at,
            updated_at: warehouse.updated_at,
            created_by: warehouse.created_by,
            updated_by: warehouse.updated_by,
            active: warehouse.active,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleDto {
    pub id: Option<i64>,
    /// The warehouse id
    pub warehouse_id: i64,
    /// YYYY-MM-DD-ShiftNumber
    pub shift_id: String,
    /// The worker id
    pub worker_id: i64,
    /// Optional start date - otherwise use the shift-ids start date and default shift start time
    pub start_date: Option<chrono::DateTime<chrono::Utc>>,
    /// Optional end date - otherwise use the shift-ids end date and default shift end time
    pub end_date: Option<chrono::DateTime<chrono::Utc>>,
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

// impl Into <Schedule> for ScheduleDto {
//     fn into(self) -> Schedule {
//         Schedule {
//             id: self.id,
//             warehouse_id: self.warehouse_id,
//             shift_id: self.shift_id,
//             worker_id: self.worker_id,
//             start_date: self.start_date,
//             end_date: self.end_date,
//             created_at: self.created_at,
//             updated_at: self.updated_at,
//             created_by: self.created_by,
//             updated_by: self.updated_by,
//             active: self.active,
//         }
//     }
// }

impl From<Schedule> for ScheduleDto {
    fn from(schedule: Schedule) -> Self {
        ScheduleDto {
            id: schedule.id,
            warehouse_id: schedule.warehouse_id,
            shift_id: schedule.shift_id,
            worker_id: schedule.worker_id,
            start_date: schedule.start_date,
            end_date: schedule.end_date,
            created_at: schedule.created_at,
            updated_at: schedule.updated_at,
            created_by: schedule.created_by,
            updated_by: schedule.updated_by,
            active: schedule.active,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateWarehouseDto {
    /// The name of the warehouse to be created
    pub name: String,
}
