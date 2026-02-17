use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

use derive_more::From;

#[derive(Debug, Serialize, Deserialize, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct StorageDto {
    pub id: i64,
    pub warehouse_id: i64,
    pub name: String,
    pub description: String,
    pub created_by: i64,
    pub updated_by: i64,
}
