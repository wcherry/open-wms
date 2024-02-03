use crate::{common::DbError, model::Address, dto::AddressDto};
use sqlx::{query_as, MySqlPool};
use log::info;

use super::{domain::*, dto::CompanyDto};

pub async fn find_all_companies(
    type_name: &String,
    pool: &MySqlPool,
) -> Result<Vec<CompanyDto>, DbError> {
    let companies: Vec<Company> = query_as("SELECT * FROM companies WHERE 
        ? = 'ALL' OR 
        (is_carrier = 1 AND ? = 'CARRIER') OR 
        (is_vendor = 1 AND ? = 'VENDOR') OR 
        (is_customer = 1 AND ? = 'CUSTOMER')")
        .bind(type_name)
        .bind(type_name)
        .bind(type_name)
        .bind(type_name)
        .fetch_all(pool)
        .await?;
    let address_ids = companies.iter().map(|c| c.address_id).collect::<Vec<u64>>();
    let addresses = find_addresses_by_ids(address_ids, pool).await?;
    let companies = companies
        .into_iter()
        .map(|c| {
            let address = addresses.iter().find(|a| a.id.unwrap_or(u64::MAX) == c.address_id).unwrap();
            CompanyDto {
                address: Some(AddressDto::from(address)),
                ..CompanyDto::from(&c)
            }
        })
        .collect::<Vec<CompanyDto>>();

    Ok(companies)
}

async fn find_addresses_by_ids(address_ids: Vec<u64>, pool: &sqlx::Pool<sqlx::MySql>) -> Result<Vec<Address>, DbError>  {
    let address_ids_str = address_ids.iter().map(|id| id.to_string()).collect::<Vec<String>>().join(",");
    let addresses: Vec<Address> = query_as(format!("SELECT * FROM addresses WHERE id IN ({})", address_ids_str).as_str())
        .fetch_all(pool)
        .await?;
    // TODO: In the future SQLx will support binding arrays as a comma-separated list for every database
    // let addresses: Vec<Address> = query_as("SELECT * FROM addresses WHERE id IN (?)")
    //     .bind(address_ids_str)
    //     .fetch_all(pool)
    //     .await?;

    Ok(addresses)
}

