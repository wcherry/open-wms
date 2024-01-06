use std::collections::HashMap;

use crate::auth::jwt_auth;
use crate::common::{AppState, DbError, ServiceError, start_of_this_week, end_of_this_week, get_date_from_map_or_default};
use crate::dto::CreateResponse;
use crate::model::{Warehouse, Schedule, Worker, WorkerSummary};
use actix_web::web::Query;
use actix_web::{get, post, web, Error, HttpResponse};
use chrono::NaiveDate;
use log::info;
use sqlx::{query_as, query, MySqlPool};

async fn find_all_warehouses(conn: &MySqlPool) -> Result<Vec<Warehouse>, DbError> {
    let warehouses = query_as("SELECT * FROM warehouses").fetch_all(conn).await?;
    Ok(warehouses)
}

async fn find_workers_for_warehouse(
    warehouse_id: u64,
    pool: &MySqlPool,
) -> Result<Vec<WorkerSummary>, DbError> {
    let workers: Vec<WorkerSummary> = query_as("SELECT 
        w.id
        ,user_id
        ,username
        ,email_address
        ,role
        ,first_name
        ,last_name
        ,phone_number
        ,default_shift_number
        ,case when default_shift_number = 1 then 'Morning' when default_shift_number = 2 then 'Swing' when default_shift_number = 3 then 'Overnight' else 'Unspecified' end AS shift
        ,default_warehouse_id
        ,wh.name AS warehouse
        ,skills
        ,address_id
        ,street1
        ,street2
        ,city
        ,state
        ,region
        ,country
        ,postal_code
        ,w.created_at
        ,w.updated_at
        ,w.created_by
        ,w.updated_by
        ,w.active
    FROM workers w 
    JOIN users u ON w.user_id = u.id
    JOIN warehouses wh ON w.default_warehouse_id = wh.id
    LEFT JOIN addresses a ON w.address_id = a.id
    WHERE ? = 0 OR default_warehouse_id = ?")
        .bind(&warehouse_id)
        .bind(&warehouse_id)
        .fetch_all(pool).await?;
    Ok(workers)

}

async fn save_worker(worker: &Worker, pool: &MySqlPool) -> Result<u64, DbError> {
    let result = query("INSERT INTO workers (user_id, phone_number, default_warehouse_id, default_shift_number, skills) VALUES (?, ?, ?, ?, ?)")
        .bind(&worker.user_id)
        .bind(&worker.phone_number)
        .bind(&worker.default_warehouse_id)
        .bind(&worker.default_shift_number)
        .bind(&worker.skills)
        .execute(pool).await?;
    Ok(result.last_insert_id())
}

async fn find_schedules_for_shift_id(
    shift_id: &String,
    pool: &MySqlPool,
) -> Result<Vec<Schedule>, DbError> {
    let schedules: Vec<Schedule> = query_as("SELECT * FROM schedules WHERE shift_id = ?")
        .bind(&shift_id)
        .fetch_all(pool).await?;
    Ok(schedules)
}

async fn find_schedules_for_timeframe(
    warehouse_id: u64,
    start_time: &NaiveDate,
    end_time: &NaiveDate,
    pool: &MySqlPool,
) -> Result<Vec<Schedule>, DbError> {
    let schedules: Vec<Schedule> = query_as("SELECT * FROM schedules WHERE start_date >= ? AND end_date <= ? AND (warehouse_id = ? OR ? = 0)")
        .bind(&start_time)
        .bind(&end_time)
        .bind(warehouse_id)
        .bind(warehouse_id)
        .fetch_all(pool).await?;
    Ok(schedules)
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
pub async fn get_all_warehouses(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let all_warehouses = find_all_warehouses(&app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} warehouses", all_warehouses.len());
    Ok(HttpResponse::Ok().json(all_warehouses)) // .into_iter().map(|it| ExceptionDto::from(it)).collect::<Vec<_>>()
}

///
/// Get all workers for a warehouse by warehouse id (all warehouses if id is 0)
///
#[utoipa::path(
    get,
    tag = "Warehouses",
    path = "/api/workers/{warehouse_id}/workers",    
    responses(
        (status = 200, description = "Successfully returned all workers for a warehouse")
    ),
)]
#[get("/warehouses/{warehouse_id}/workers")]
pub async fn get_all_workers_for_warehouse(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
    path: web::Path<u64>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = path.into_inner();
    let all_workers = find_workers_for_warehouse(warehouse_id, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} workers for {} warehouse", all_workers.len(), warehouse_id);
    Ok(HttpResponse::Ok().json(all_workers)) // .into_iter().map(|it| ExceptionDto::from(it)).collect::<Vec<_>>()
}

///
/// Get all schedules for a warehouse by warehouse id (all warehouses if id is 0)
///
#[utoipa::path(
    // get,
    tag = "Schedules",
    path = "/api/schedules/",
    params (
        ("warehouseId"=u64,Query, description="Warehouse-id to limit the search by (0 denotes all)"),
        ("startDate"=Date, Query, description="The begining date to limit the search by (defaults to start of this week)"),
        ("endDate"=Date, Query, description="The end date to limit the search by (defaults to end of this week)"),
    ),
    responses(
        (status = 200, body=Vec<Schedule>, description = "Successfully returned all schedules for all or a single warehouse")
    ),
)]
#[get("/schedules")]
pub async fn get_all_schedules(
    Query(query): Query<HashMap<String, String>>,
    _jwt: jwt_auth::AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query.get("warehouseId").unwrap_or(&"0".to_string()).parse::<u64>().unwrap_or_default(); 
    let start_date = get_date_from_map_or_default(&query, "startDate", start_of_this_week());
    let end_date = get_date_from_map_or_default(&query, "endDate", end_of_this_week());

    let all_schedules: Vec<Schedule> = find_schedules_for_timeframe(warehouse_id, &start_date, &end_date, &app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} workers for {} warehouse", all_schedules.len(), warehouse_id);
    Ok(HttpResponse::Ok().json(all_schedules))
}



#[utoipa::path(
    post,
    tag = "Warehouses",
    path = "/api/worker",
    request_body = Worker,
    responses(
        (status = 200, body=CreateResponse, description = "Successfully created a worker") //, response = CreateResponse
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/worker")]
pub async fn create_worker(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<Worker>,
) -> Result<HttpResponse, Error> {
    let id = save_worker(&body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateResponse {
        id,
        message: String::from("Created new worker"),
    }))
}


