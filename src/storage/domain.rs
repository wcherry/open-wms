use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;
use derive_more::Into;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    pub id: Option<i64>,
    pub name: String,
    /// The putaway region this space belongs to
    pub storage_region: Option<String>,
    pub space_type: String,
    pub scan_code: String,
    pub warehouse_id: i64,
    pub shelf_width: Option<f32>,
    pub shelf_height: Option<f32>,
    pub shelf_depth: Option<f32>,
    pub temperture: Option<f32>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
}
