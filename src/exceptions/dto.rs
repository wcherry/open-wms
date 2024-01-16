use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

use derive_more::From;

use super::domain::Exception;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionDto {
    pub id: Option<u64>,
    pub status: String,
    pub message: String,
    pub warehouse_id: u64,
    pub level: i32,
    pub code: i32,
    pub ref_id: Option<u64>,
    /// METADATA: Created at timestamp
    #[serde(rename = "timestamp")]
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

impl ExceptionDto {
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
            active: Some(true),
        }
    }

    pub fn eq(&self, other: &Exception) -> bool {
        self.warehouse_id == other.warehouse_id
            && self.level == other.level
            && self.code == other.code
            && self.ref_id == other.ref_id
            && (self.active.unwrap_or(true) == other.active.unwrap_or(true))
    }
}


impl Into <Exception> for ExceptionDto {
    fn into(self) -> Exception {
        Exception {
            id: self.id,
            status: self.status,
            message: self.message,
            warehouse_id: self.warehouse_id,
            level: self.level,
            code: self.code,
            ref_id: self.ref_id,
            created_at: self.created_at,
            updated_at: self.updated_at,
            created_by: self.created_by,
            updated_by: self.updated_by,
            active: self.active,
        }
    }
}

