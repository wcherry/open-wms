use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

use crate::dto::AddressDto;

use super::domain::Company;


#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct CompanyDto {
    pub id: Option<u64>,
    pub name: String,
    pub address_id: u64,
    pub contact_name: Option<String>,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub contact_fax: Option<String>,
    pub contact_url: Option<String>,
    pub address: Option<AddressDto>,
    pub is_carrier: bool,
    pub is_vendor: bool,
    pub is_customer: bool,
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

impl From<&Company> for CompanyDto {
    fn from(company: &Company) -> Self {
        CompanyDto {
            id: company.id,
            name: company.name.clone(),
            address_id: company.address_id,
            contact_name: company.contact_name.clone(),
            contact_phone: company.contact_phone.clone(),
            contact_email: company.contact_email.clone(),
            contact_fax: company.contact_fax.clone(),
            contact_url: company.contact_url.clone(),
            address: None,
            is_carrier: company.is_carrier,
            is_vendor: company.is_vendor,
            is_customer: company.is_customer,
            created_at: company.created_at,
            updated_at: company.updated_at,
            created_by: company.created_by,
            updated_by: company.updated_by,
            active: company.active,
        }
    }
}