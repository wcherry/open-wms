//! Customer orders and load planning (agent_docs/design.md §17.1, §17.2).

pub mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};
use log::info;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{require, Permission};
use crate::common::{query_i64, AppState, FlowError, ServiceError};
use crate::dto::CreateResponseDto;
use crate::integrations::{emit, event};

pub use service::{
    ImportResult, ImportedOrder, Order, OrderActionDto, OrderDetail, OrderDto, OrderLine, OrderLineDto, OrderLoad, PlanLineDto, PlanLoadsDto,
    PlanOrdersDto, PlannedLoad,
};
use service::*;

fn internal(e: impl std::fmt::Display) -> Error {
    ServiceError::InternalServerError(e.to_string()).into()
}

/// Orders, most urgent first (shipped and cancelled last). The total is in `x-total_count`.
#[utoipa::path(
    tag = "Orders",
    path = "/api/orders",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or absent: every warehouse"),
        ("status" = Option<String>, Query, description = "One status, or several separated by commas"),
        ("customerId" = Option<i64>, Query),
        ("q" = Option<String>, Query, description = "Order number, customer PO or ship-to name contains this"),
        ("from" = Option<String>, Query, description = "Requested ship date on or after (YYYY-MM-DD)"),
        ("to" = Option<String>, Query, description = "Requested ship date on or before (YYYY-MM-DD)"),
        ("page" = Option<i64>, Query),
        ("pageSize" = Option<i64>, Query, description = "1 to 500, default 50"),
    ),
    responses((status = 200, body = Vec<Order>), (status = 400, description = "A filter isn't valid")),
)]
#[get("/orders")]
pub async fn get_orders(
    web::Query(query): web::Query<HashMap<String, String>>,
    _user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let text = |key: &str| query.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let statuses: Vec<String> = text("status").map(|s| s.split(',').map(|x| x.trim().to_uppercase()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    if let Some(bad) = statuses.iter().find(|s| !order_status::ALL.contains(&s.as_str())) {
        return Err(ServiceError::BadRequest(format!("status must be one of {}: {bad}", order_status::ALL.join(", "))).into());
    }
    let day = |key: &str| -> Result<Option<String>, ServiceError> {
        match text(key) {
            Some(v) => chrono::NaiveDate::parse_from_str(&v, "%Y-%m-%d")
                .map(|d| Some(d.format("%Y-%m-%d").to_string()))
                .map_err(|_| ServiceError::BadRequest(format!("{key} must be a date (YYYY-MM-DD): {v}"))),
            None => Ok(None),
        }
    };
    let customer = query_i64(&query, "customerId", 0)?;
    let filter = OrderFilter {
        warehouse_id: query_i64(&query, "warehouseId", 0)?,
        statuses,
        customer_company_id: (customer > 0).then_some(customer),
        search: text("q"),
        from: day("from")?,
        to: day("to")?,
    };
    let page = query_i64(&query, "page", 0)?.max(0);
    let page_size = query_i64(&query, "pageSize", 50)?;
    if !(1..=500).contains(&page_size) {
        return Err(ServiceError::BadRequest(format!("pageSize must be 1 to 500: {page_size}")).into());
    }
    let mut conn = app_state.pool.acquire().await.map_err(internal)?;
    let (orders, total) = find_orders(&mut conn, &filter, page, page_size).await?;
    Ok(HttpResponse::Ok().append_header(("x-total_count", total)).json(orders))
}

/// An order with its lines (planned, allocated, picked and shipped quantities) and the loads it is on.
#[utoipa::path(
    tag = "Orders",
    path = "/api/orders/{id}",
    params(("id" = i64, Path)),
    responses((status = 200, body = OrderDetail), (status = 404, description = "No such order")),
)]
#[get("/orders/{id}")]
pub async fn get_order(path: web::Path<i64>, _user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app_state.pool.acquire().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(find_detail(&mut conn, path.into_inner()).await?))
}

fn emit_created(app_state: &AppState, id: i64, dto: &OrderDto) {
    emit(app_state, event::ORDER_CREATED, serde_json::json!({ "orderId": id, "orderNumber": dto.order_number.trim(),
        "warehouseId": dto.warehouse_id, "customerCompanyId": dto.customer_company_id }));
}

/// Create an order
///
/// Lines may give a unit (`uom`) or a GTIN; quantities are kept in base units. An order number
/// already used in the warehouse is a 409, so an ERP can resend an order safely. Needs
/// MANAGE_OPERATIONS (an API key with that role works).
#[utoipa::path(
    tag = "Orders",
    path = "/api/orders",
    request_body = OrderDto,
    responses(
        (status = 200, body = CreateResponseDto, description = "The new order (status NEW)"),
        (status = 400, description = "The order isn't valid"),
        (status = 409, description = "The order number is already used in the warehouse"),
    ),
)]
#[post("/orders")]
pub async fn post_order(web::Json(body): web::Json<OrderDto>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app_state.pool).await.map_err(internal)?;
    let id = create_order(&mut trans, &body, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    emit_created(&app_state, id, &body);
    info!("User {} created order {} ({id})", user.user_id, body.order_number.trim());
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Created".to_string() }))
}

/// Import orders from CSV
///
/// One row per order line, with a header row. Needs `order`, `sku` and `qty` columns; the
/// others (`unit`, `customer`, `customerPo`, `shipToName`, `address1`, `address2`, `city`,
/// `state`, `postalCode`, `country`, `phone`, `email`, `shipDate`, `deliveryDate`, `priority`,
/// `shipMethod`, `carrier`, `lot`, `minDaysToExpiry`) are optional, and an order's details come
/// from its first row. Customers and carriers are matched by name or id. Orders already in the
/// warehouse are skipped. Nothing is saved if any row is wrong. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Orders",
    path = "/api/orders/import",
    params(("warehouseId" = i64, Query)),
    request_body(content = String, content_type = "text/csv"),
    responses((status = 200, body = ImportResult), (status = 400, description = "A row isn't valid; the message names its line")),
)]
#[post("/orders/import")]
pub async fn post_import_orders(
    web::Query(query): web::Query<HashMap<String, String>>,
    body: String,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    if warehouse_id <= 0 {
        return Err(ServiceError::BadRequest("warehouseId is required".to_string()).into());
    }
    let mut trans = crate::db::begin_write(&app_state.pool).await.map_err(internal)?;
    let (result, _) = import_orders(&mut trans, warehouse_id, &body, user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    for o in &result.created {
        emit(app_state.get_ref(), event::ORDER_CREATED, serde_json::json!({ "orderId": o.id, "orderNumber": o.order_number, "warehouseId": warehouse_id }));
    }
    info!("User {} imported {} orders ({} skipped)", user.user_id, result.created.len(), result.skipped.len());
    Ok(HttpResponse::Ok().json(result))
}

/// Edit an order
///
/// Replaces the details and lines. Only a NEW or ON_HOLD order that isn't on a load can be
/// edited. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Orders",
    path = "/api/orders/{id}",
    params(("id" = i64, Path)),
    request_body = OrderDto,
    responses(
        (status = 200, body = OrderDetail),
        (status = 400, description = "The order isn't valid"),
        (status = 404, description = "No such order"),
        (status = 409, description = "The order is past NEW, planned onto a load, or its new number is taken"),
    ),
)]
#[put("/orders/{id}")]
pub async fn put_order(
    path: web::Path<i64>,
    web::Json(body): web::Json<OrderDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app_state.pool).await.map_err(internal)?;
    update_order(&mut trans, id, &body, user.user_id).await?;
    let detail = find_detail(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    Ok(HttpResponse::Ok().json(detail))
}

/// Hold, release or cancel an order
///
/// HOLD (a NEW or ALLOCATED order) releases its pending picks; RELEASE returns it to the status
/// its lines give it; CANCEL releases its pending picks and takes it off loads that haven't left,
/// and is refused while something is picked but not shipped. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Orders",
    path = "/api/orders/{id}/status",
    params(("id" = i64, Path)),
    request_body = OrderActionDto,
    responses(
        (status = 200, body = OrderDetail),
        (status = 400, description = "Unknown action"),
        (status = 404, description = "No such order"),
        (status = 409, description = "The order's status doesn't allow it"),
    ),
)]
#[put("/orders/{id}/status")]
pub async fn put_order_status(
    path: web::Path<i64>,
    web::Json(body): web::Json<OrderActionDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut trans = crate::db::begin_write(&app_state.pool).await.map_err(internal)?;
    let change = act_on_order(&mut trans, id, &body, user.user_id).await?;
    let detail = find_detail(&mut trans, id).await?;
    trans.commit().await.map_err(internal)?;
    if change.from != change.to {
        emit_changes(&app_state, &[change]);
    }
    Ok(HttpResponse::Ok().json(detail))
}

/// Plan the day's orders onto loads
///
/// Groups the open orders in the warehouse due to ship by `date` (and with something still to
/// plan) by carrier, customer or ship method. With `preview` it only returns the groups;
/// otherwise it creates a SCHEDULED shipping load per group carrying what is left of each order.
/// Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Orders",
    path = "/api/orders/plan",
    request_body = PlanLoadsDto,
    responses((status = 200, body = Vec<PlannedLoad>), (status = 400, description = "Bad date or grouping")),
)]
#[post("/orders/plan")]
pub async fn post_plan_loads(web::Json(body): web::Json<PlanLoadsDto>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let planned = plan_loads(&app_state, &body, &user).await?;
    Ok(HttpResponse::Ok().json(planned))
}

/// Plan orders onto a shipping load
///
/// Whole orders (`orderIds`: whatever isn't planned yet) or chosen lines and quantities
/// (`lines`, a partial shipment). The load must be a SCHEDULED or PICKING shipping load in the
/// order's warehouse; orders on hold, cancelled or shipped are refused. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Orders",
    path = "/api/loads/{id}/orders",
    params(("id" = i64, Path, description = "Id of the load")),
    request_body = PlanOrdersDto,
    responses(
        (status = 200, body = Vec<crate::picking::LoadLine>, description = "The load's lines now"),
        (status = 400, description = "The load or an order can't be planned, or a quantity is too high"),
        (status = 404, description = "No such load, order or line"),
    ),
)]
#[post("/loads/{id}/orders")]
pub async fn post_load_orders(
    path: web::Path<i64>,
    web::Json(body): web::Json<PlanOrdersDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let load_id = path.into_inner();
    let mut trans = crate::db::begin_write(&app_state.pool).await.map_err(internal)?;
    let order_ids = plan_onto_load(&mut trans, load_id, &body, user.user_id).await?;
    let lines = crate::picking::find_lines(load_id, &mut trans).await.map_err(FlowError::from)?;
    trans.commit().await.map_err(internal)?;
    info!("User {} planned orders {:?} onto load {load_id}", user.user_id, order_ids);
    Ok(HttpResponse::Ok().json(lines))
}

/// Take an order off a load
///
/// Releases its pending picks on the load. Refused once anything of the order is picked there.
/// Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Orders",
    path = "/api/loads/{id}/orders/{order_id}",
    params(("id" = i64, Path, description = "Id of the load"), ("order_id" = i64, Path)),
    responses(
        (status = 200, body = CreateResponseDto),
        (status = 400, description = "The load is finished"),
        (status = 404, description = "The order isn't on the load"),
        (status = 409, description = "Part of the order is already picked"),
    ),
)]
#[delete("/loads/{id}/orders/{order_id}")]
pub async fn delete_load_order(path: web::Path<(i64, i64)>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    require(&user, Permission::ManageOperations)?;
    let (load_id, order_id) = path.into_inner();
    let mut trans = crate::db::begin_write(&app_state.pool).await.map_err(internal)?;
    unplan_from_load(&mut trans, load_id, order_id, user.user_id).await?;
    let changes = refresh_orders(&mut trans, &[order_id], user.user_id).await?;
    trans.commit().await.map_err(internal)?;
    emit_changes(&app_state, &changes);
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: order_id, message: format!("Took order {order_id} off load {load_id}") }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_orders)
        .service(post_import_orders)
        .service(post_plan_loads)
        .service(get_order)
        .service(post_order)
        .service(put_order)
        .service(put_order_status)
        .service(post_load_orders)
        .service(delete_load_order);
}
