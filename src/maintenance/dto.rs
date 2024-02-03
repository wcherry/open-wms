use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

//use derive_more::From;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MantainanceDto {
    pub id: Option<u64>,
    pub warehouse_id: u64,
    pub issue_type: String, 
    pub description: String,
    pub status: String,
    pub priority: String,
    pub assigned_to: Option<u64>,
    pub assigned_by: Option<u64>,
    pub assigned_at: Option<chrono::DateTime<chrono::Utc>>,
    pub resolved_by: Option<u64>,
    pub resolved_at: Option<chrono::DateTime<chrono::Utc>>,
    pub resolved_notes: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignMantainanceIssueDto {
    pub assignee: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResolveMantainanceIssueDto {
    pub resolver: u64,
    pub note: String,
}