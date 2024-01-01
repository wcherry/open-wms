use crate::auth::jwt_auth;
use crate::common::{AppState, DbError, ServiceError};
use crate::dtos::CreateResponse;
use crate::model::{Warehouse, Schedule, User, Worker, WorkerSummary};
use actix_web::{get, post, web, Error, HttpResponse};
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
        ,default_role AS role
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
    let result = query("INSERT INTO workers (default_warehouse_id, first_name, last_name, email, phone_number, password, role, default_shift_number) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&worker.default_warehouse_id)
        .bind(&worker.phone_number)
        .bind(&worker.default_shift_number)
        .execute(pool).await?;
    Ok(result.last_insert_id())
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

#[utoipa::path(
    post,
    tag = "Warehouses",
    path = "/api/worker",
    request_body = Worker,
    responses(
        (status = 200, description = "Successfully created a worker") //, response = CreateResponse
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


