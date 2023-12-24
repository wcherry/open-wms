use crate::auth::jwt_auth;
use crate::common::{AppState, DbError, ServiceError};
use crate::inventory::add_to_inventory;
use crate::model::{CreateLoad, CreateLoadResp, Load, Pallet};
use actix_web::{get, post, web, Error, HttpResponse};
use log::info;
use sqlx::{query, query_as, MySqlPool};

async fn find_all_loads(pool: &MySqlPool) -> Result<Vec<Load>, DbError> {
    let loads = query_as("SELECT loads.*, IFNULL(cnt.pallets, 0) number_of_pallets FROM loads LEFT JOIN 
        (SELECT load_id, COUNT(1) pallets FROM load_pallets GROUP BY load_id) cnt ON cnt.load_id = loads.id
    ")
                    .fetch_all(pool).await?;
    Ok(loads)
}

async fn insert_load(conn: &mut sqlx::MySqlConnection, load: &Load) -> Result<u64, DbError> {
    let result = query("INSERT INTO loads (load_type, status, warehouse_id, customer_address_id, dock, reference_number, expected_delivery) VALUES (?,?,?,?,?,?,?)")
        .bind(&load.load_type)
        .bind(&load.status)
        .bind(load.warehouse_id)
        .bind(load.customer_address_id)
        .bind(&load.dock)
        .bind(&load.reference_number)
        .bind(load.expected_delivery)
        .execute(conn).await?;

    Ok(result.last_insert_id())
}

async fn insert_pallet(conn: &mut sqlx::MySqlConnection, pallet: &Pallet) -> Result<u64, DbError> {
    let result = query("INSERT INTO pallets (scan_code, warehouse_id) VALUES (?,?)")
        .bind(&pallet.scan_code)
        .bind(pallet.warehouse_id)
        .execute(conn)
        .await?;

    Ok(result.last_insert_id())
}

async fn save_load(create: CreateLoad, pool: &MySqlPool) -> Result<u64, DbError> {
    let load = create.load;
    let mut trans: sqlx::Transaction<'_, sqlx::MySql> = pool.begin().await?;
    let conn: &mut sqlx::MySqlConnection = &mut trans;

    let load_id = insert_load(conn, &load).await?;

    // create pallets
    for mut pallet in create.pallets {
        pallet.warehouse_id = load.warehouse_id;
        let pallet_id = insert_pallet(conn, &pallet).await?;
        // add items to inventory
        for mut lot in pallet.lots.into_iter() {
            lot.pallet_id = Some(pallet_id);
            lot.warehouse_id = load.warehouse_id;
            add_to_inventory(lot, conn).await?;
        }
    }
    trans.commit().await?;

    Ok(load_id)
}

///
/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Loads",
    path = "/api/loads",    
    responses(
        (status = 200, description = "Successfully returned all loads")
    ),
)]
#[get("/loads")]
pub async fn get_all_loads(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
) -> Result<HttpResponse, Error> {
    let all_loads = find_all_loads(&app_state.pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} loads", all_loads.len());
    Ok(HttpResponse::Ok().json(all_loads))
}

#[utoipa::path(
    post,
    tag = "Load",
    path = "/api/load",
    request_body = CreateLoad,
    responses(
        (status = 200, description = "Successfully created a load")
    ),
    security(
        ("api_key" = [])
    ),
)]
#[post("/load")]
pub async fn create_load(
    app_state: web::Data<AppState>,
    _jwt: jwt_auth::AuthenticatedUser,
    web::Json(body): web::Json<CreateLoad>,
) -> Result<HttpResponse, Error> {
    let id = save_load(body, &app_state.pool)
        .await
        .map_err(|err| ServiceError::BadRequest(err.to_string()))?;

    Ok(HttpResponse::Ok().json(CreateLoadResp {
        id,
        message: String::from("Created new load"),
    }))
}
