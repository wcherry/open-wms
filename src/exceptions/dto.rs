use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

use derive_more::From;

use super::domain::{Exception, ExceptionCode, ExceptionLevel};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, From)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionDto {
    pub id: Option<i64>,
    pub status: String,
    pub message: String,
    pub warehouse_id: i64,
    pub level: i32,
    pub code: i32,
    pub ref_id: Option<i64>,
    /// METADATA: Created at timestamp
    #[serde(rename = "timestamp")]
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

impl ExceptionDto {
    /// A new exception raised by the system (`created_by` 0); see [`ExceptionDto::created_by`].
    pub fn new(message: String, warehouse_id: i64, level: ExceptionLevel, code: ExceptionCode, ref_id: i64) -> Self {
        Self {
            id: None,
            status: String::from("NEW"),
            level: level as i32,
            code: code as i32,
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

    /// Records the user whose action raised the exception.
    pub fn created_by(mut self, user_id: i64) -> Self {
        self.created_by = Some(user_id);
        self.updated_by = Some(user_id);
        self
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

