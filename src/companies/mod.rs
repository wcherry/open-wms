mod service;
mod domain;
mod dto;

use std::collections::HashMap;
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, ServiceError};
use actix_web::{get, web, Error, HttpResponse};
use log::info;

use service::*;
// use domain::*;
pub use dto::*;

///
/// Get all companies
///
#[utoipa::path(
    get,
    tag = "Companies",
    path = "/api/companies",    
    responses(
        (status = 200, body = Vec<CompanyDto>, description = "Successfully returned all companies")
    ),
)]
#[get("/companies")]
pub async fn get_all_companies(
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let all = &String::from("ALL");
    let type_name = query.get("type").unwrap_or(all); 
    let all_companies = find_all_companies(type_name, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} companies", all_companies.len());
    Ok(HttpResponse::Ok().json(all_companies))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_all_companies);
}