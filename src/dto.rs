use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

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
pub struct BadgeSignInDto {
    pub scan_code : String,
    pub pin: String,
    pub device_id: String,
    pub latitude: f64,
    pub longitude: f64,
}