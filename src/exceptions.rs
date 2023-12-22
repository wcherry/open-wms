use std::collections::HashMap;

use crate::common::{DbError, ServiceError, AppState};
use crate::dto::ExceptionDto;
use crate::model::Exception;
use crate::schema::exceptions;
use actix_web::{get, web, Error, HttpResponse, post};
use diesel::sql_types::Integer;
use diesel::{prelude::*, sql_query, MysqlConnection, insert_into, update};
use crate::auth::jwt_auth;
use log::info;


fn find_all_exceptions(conn: &mut MysqlConnection, warehouse_id: i32, _timeframe_id: i32) -> Result<Vec<Exception>, DbError> {
    let exceptions = sql_query("SELECT * FROM exceptions WHERE (? = 0 or warehouse_id = ?)")
        .bind::<Integer,_>(warehouse_id)
        .bind::<Integer,_>(warehouse_id)
        .get_results(conn)?;
    Ok(exceptions)
}

fn insert_sample(conn: &mut MysqlConnection, exception: Exception) -> Result<usize, DbError> {
    let result = insert_into(exceptions::dsl::exceptions).values(exception).execute(conn)?;

    info!("result {}", &result);
    Ok(result)
}

/// Only the status is allowed to be updated
fn update_sample(conn: &mut MysqlConnection, exception: Exception) -> Result<usize, DbError> {
    let result = update(exceptions::dsl::exceptions.filter(exceptions::id.eq(exception.id)))
        .set( exceptions::status.eq(exception.status))
        .execute(conn)?;

    info!("result {}", &result);
    Ok(result)
}

///
/// Get all exceptions
///
#[utoipa::path(
    get,
    tag = "Exceptions",
    path = "/api/exceptions",    
    responses(
        (status = 200, description = "Successfully returned all exceptions")
    ),
)]
#[get("/exceptions")]
pub async fn get_all_exceptions(web::Query(query): web::Query<HashMap<String, String>>,app_state: web::Data<AppState>,jwt: jwt_auth::AuthenticatedUser) -> Result<HttpResponse, Error> {
    const DEFAULT_WAREHOUSE: i32 = 0;
    const DEFAULT_TIMEFRAME: i32 = 0;
    // const _auth_id = jwt.user_id;
    let warehouse_id = match query.get("warehouseId") {
        Some(n) => { let i: i32 = n.parse().expect("Not a valid number"); i},
        _ => DEFAULT_WAREHOUSE
    };
    let timeframe_id = match query.get("timeframeId") {
        Some(n) => { let i: i32 = n.parse().expect("Not a valid number"); i},
        _ => DEFAULT_TIMEFRAME
    };
    
    let all_exceptions = web::block(move || {
        let mut conn = app_state.pool.get()?;
        find_all_exceptions(&mut conn,warehouse_id,timeframe_id)
    })
    .await?
    .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} exceptions", all_exceptions.len());
    Ok(HttpResponse::Ok().json(all_exceptions.into_iter().map(|it| ExceptionDto::from(it)).collect::<Vec<_>>()))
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