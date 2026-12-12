use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Mantainance {
    pub id: i64,
    pub warehouse_id: i64,
    pub issue_type: String, 
    pub description: String,
    pub status: String,
    pub priority: String,
    pub assigned_to: Option<i64>,
    pub assigned_by: Option<i64>,
    pub assigned_at: Option<chrono::DateTime<chrono::Utc>>,
    pub resolved_by: Option<i64>,
    pub resolved_at: Option<chrono::DateTime<chrono::Utc>>,
    pub resolved_notes: Option<String>,
    /// Whether a photo was attached (`GET /api/maintenance/{id}/photo`)
    #[sqlx(default)]
    pub has_photo: bool,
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
