use serde::{Serialize, Deserialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: u64,
    pub username: String,
    pub password: Option<String>,
    pub email_address: String,
    pub role: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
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
