use serde::{Serialize, Deserialize};
use utoipa::ToSchema;

use crate::model::Address;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateResponseDto {
    /// The id of the created resource
    pub id: i64,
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

/// Address and contact information for a customer/vendor and/or warehouse
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddressDto {
    pub id: Option<i64>,
    pub street1: String,
    pub street2: Option<String>,
    pub city: String,
    pub state: String,
    pub region: Option<String>,
    pub country: String,
    pub postal_code: String,
    pub latitude: Option<f32>,
    pub longitude: Option<f32>,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub contact_fax: Option<String>,
    pub contact_url: Option<String>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
}

impl From<&Address> for AddressDto {
    fn from(address: &Address) -> Self {
        AddressDto {
            id: address.id,
            street1: address.street1.clone(),
            street2: address.street2.clone(),
            city: address.city.clone(),
            state: address.state.clone(),
            region: address.region.clone(),
            country: address.country.clone(),
            postal_code: address.postal_code.clone(),
            latitude: address.latitude,
            longitude: address.longitude,
            contact_name: address.contact_name.clone(),
            contact_phone: address.contact_phone.clone(),
            contact_email: address.contact_email.clone(),
            contact_fax: address.contact_fax.clone(),
            contact_url: address.contact_url.clone(),
            created_at: address.created_at,
            updated_at: address.updated_at,
            created_by: address.created_by,
            updated_by: address.updated_by,
            active: address.active,
        }
    }
}