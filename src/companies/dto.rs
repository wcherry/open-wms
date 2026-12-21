use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

use crate::dto::AddressDto;

use super::domain::Company;


#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct CompanyDto {
    /// Unique identifier
    pub id: Option<i64>,
    /// Company name
    pub name: String,
    /// Address id of primary address
    pub address_id: Option<i64>,
    /// Contact name for company
    pub contact_name: Option<String>,
    /// Contact phone number for company
    pub contact_phone: Option<String>,
    /// Contact email for company
    pub contact_email: Option<String>,
    /// Contact fax for company
    pub contact_fax: Option<String>,
    /// Contact URL for company
    pub contact_url: Option<String>,
    /// Where a vendor wants receipt reports (design.md §19.2); else `contactEmail`
    #[serde(default)]
    pub receiving_report_email: Option<String>,
    /// A carrier's free time in the yard before detention, in hours (design.md §19.3)
    #[serde(default)]
    pub detention_free_hours: Option<i64>,
    /// Optional address for company
    pub address: Option<AddressDto>,
    /// Flag indicating if company is a carrier
    pub is_carrier: bool,
    /// Flag indicating if company is a vendor
    pub is_vendor: bool,
    /// Flag indicating if company is a customer
    pub is_customer: bool,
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
            receiving_report_email: company.receiving_report_email.clone(),
            detention_free_hours: company.detention_free_hours,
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