use crate::{common::DbError, model::Address, dto::AddressDto};
use sqlx::{query_as, SqlitePool};

use super::{domain::*, dto::CompanyDto};

pub async fn find_all_companies(
    type_name: &String,
    pool: &SqlitePool,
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
    let mut address_ids = companies.iter().filter_map(|c| c.address_id).collect::<Vec<i64>>();
    address_ids.sort_unstable();
    address_ids.dedup();
    let addresses = find_addresses_by_ids(&address_ids, pool).await?;
    let companies = companies
        .into_iter()
        .map(|c| {
            // A company may have no address, or point at one that no longer exists.
            let address = c.address_id.and_then(|id| addresses.iter().find(|a| a.id == Some(id)));
            CompanyDto {
                address: address.map(AddressDto::from),
                ..CompanyDto::from(&c)
            }
        })
        .collect::<Vec<CompanyDto>>();

    Ok(companies)
}

async fn find_addresses_by_ids(address_ids: &[i64], pool: &sqlx::SqlitePool) -> Result<Vec<Address>, DbError>  {
    if address_ids.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = vec!["?"; address_ids.len()].join(",");
    let mut q = query_as(sqlx::AssertSqlSafe(format!("SELECT * FROM addresses WHERE id IN ({placeholders})")));
    for id in address_ids {
        q = q.bind(id);
    }
    Ok(q.fetch_all(pool).await?)
}
