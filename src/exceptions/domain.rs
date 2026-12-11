use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Exception {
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

impl PartialEq for Exception {
    fn eq(&self, other: &Self) -> bool {
        self.warehouse_id == other.warehouse_id
            && self.level == other.level
            && self.code == other.code
            && self.ref_id == other.ref_id
            && (self.active.unwrap_or(true) == other.active.unwrap_or(true))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAction {
    pub text: String,
    pub action_id: i32,
    pub ref_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveActionResponse {
    pub action_id: i32,
    pub ref_id: i64,
    pub note: Option<String>,
}
