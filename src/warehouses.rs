use crate::common::{DbError, ServiceError, AppState};
use crate::model::Warehouse;
use actix_web::{get, web, Error, HttpResponse};
use diesel::{prelude::*, sql_query, MysqlConnection};
use crate::auth::jwt_auth;
use log::info;


fn find_all_warehouses(conn: &mut MysqlConnection) -> Result<Vec<Warehouse>, DbError> {
    let warehouses = sql_query("SELECT * FROM warehouses").get_results(conn)?;
    Ok(warehouses)
}

///
/// Get all warehouses
///
#[utoipa::path(
    get,
    tag = "Warehouses",
    path = "/api/warehouses",    
    responses(
        (status = 200, description = "Successfully returned all warehouses")
    ),
)]
#[get("/warehouses")]
pub async fn get_all_warehouses(app_state: web::Data<AppState>,jwt: jwt_auth::AuthenticatedUser) -> Result<HttpResponse, Error> {
    let all_warehouses = web::block(move || {
        let mut conn = app_state.pool.get()?;
        find_all_warehouses(&mut conn)
    })
    .await?
    .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} warehouses", all_warehouses.len());
    Ok(HttpResponse::Ok().json(all_warehouses)) // .into_iter().map(|it| ExceptionDto::from(it)).collect::<Vec<_>>()
}

// #[utoipa::path(
//     post,
//     tag = "Sample",
//     path = "/api/samples",
//     request_body = Sample,    
//     responses(
//         (status = 200, description = "Successfully returned all samples")
//     ),
//     security(
//         ("api_key" = [])
//     ),
// )]
// #[post("/exception")]
// pub async fn create_sample(
//     app_state: web::Data<AppState>,
//     _jwt: jwt_auth::AuthenticatedUser,
//     web::Json(body): web::Json<ExceptionDto>,
// ) -> Result<HttpResponse, Error> {
//     web::block(move || {
//         let mut conn = app_state.pool.get()?;
//         if body.id.is_none() {
//             insert_sample(&mut conn, body.into())
//         } else {
//             update_sample(&mut conn, body.into())
//         }
//     })
//     .await?
//     .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

//     Ok(HttpResponse::Ok().json("Saved Sample"))
// }