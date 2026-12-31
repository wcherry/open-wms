mod domain;
mod dto;
pub mod ledger;
mod service;
pub mod uom;

use std::collections::HashMap;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{query_i64, AppState, ServiceError};
use actix_web::{get, patch, post, put, web, Error, HttpResponse};
use crate::dto::CreateResponseDto;
use log::info;

use service::*;
use domain::*;

pub use service::find_all_inventory;
pub use domain::ItemSummary;

///
/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Inventory",
    path = "/api/inventory",    
    responses(
        (status = 200, description = "Successfully returned all inventory")
    ),
)]
#[get("/inventory")]
pub async fn get_all_inventory(
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let inventory = find_all_inventory_summary(warehouse_id, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} inventory", inventory.len());
    Ok(HttpResponse::Ok().json(inventory))
}

/// Get all loads
///
#[utoipa::path(
    get,
    tag = "Inventory",
    path = "/api/inventory/{id}/lots",    
    responses(
        (status = 200, description = "Successfully returned all inventory")
    ),
)]
#[get("/inventory/{id}/lots")]
pub async fn get_all_inventory_for_item(
    path: web::Path<String>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let sku: String = path.into_inner();
    let lots = find_all_inventory_by_sku(sku, &app_state)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;

    info!("Returning {} inventory lots", lots.len());
    Ok(HttpResponse::Ok().json(lots))
}

/// Define a new item
///
/// Gets a base unit from `defaultUom`. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    post,
    tag = "Inventory",
    path = "/api/items",
    request_body = Item,
    responses(
        (status = 200, body = CreateResponseDto, description = "Successfully added an item"),
        (status = 400, description = "No SKU or name, a negative size, weight or cost, or a temperature range upside down"),
        (status = 403, description = "The caller may not manage operations"),
        (status = 409, description = "The SKU is already an item"),
    ),
)]
#[post("/items")]
pub async fn post_item(
    web::Json(body): web::Json<Item>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageOperations)?;
    let item_id = save_item(auth, body, &app_state).await.map_err(ServiceError::from)?;

    info!("Created item with  {}", item_id);
    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id: item_id,
        message: String::from("Created new item"),
    }))
}

/// Creates or updates items in bulk, matched by SKU. Admin only.
#[utoipa::path(
    tag = "Inventory",
    path = "/api/items",
    request_body = Vec<dto::ItemDto>,
    responses(
        (status = 200, body = crate::dto::CreateResponseDto, description = "How many items were created and updated"),
        (status = 403, description = "The caller is not an admin"),
    ),
)]
#[patch("/items")]
pub async fn patch_items(
    web::Json(body): web::Json<Vec<dto::ItemDto>>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageOperations)?;
    let (number_created, number_updated) = sync_items(auth, body, &app_state).await.map_err(ServiceError::from)?;

    info!("Created {} items and updated {} items", number_created, number_updated);
    Ok(HttpResponse::Ok().json(CreateResponseDto {
        id: 0,
        message: format!("Created {} items and updated {} items", number_created, number_updated),
    }))
}

/// The inventory ledger: every change to a lot's quantity, location or status, newest first
/// (agent_docs/design.md §16.1).
#[utoipa::path(
    tag = "Inventory",
    path = "/api/inventory/transactions",
    params(
        ("warehouseId" = Option<i64>, Query, description = "0 or absent: every warehouse"),
        ("sku" = Option<String>, Query),
        ("lotId" = Option<i64>, Query),
        ("type" = Option<String>, Query, description = "RECEIVE, PUTAWAY, MOVE, PICK, SHIP, COUNT or DISPOSE"),
        ("from" = Option<String>, Query, description = "First day, YYYY-MM-DD"),
        ("to" = Option<String>, Query, description = "Last day, YYYY-MM-DD"),
        ("page" = Option<i64>, Query, description = "From 0"),
        ("pageSize" = Option<i64>, Query, description = "1 to 500, default 50"),
        ("format" = Option<String>, Query, description = "csv: every matching row (up to 100,000), with costs, for the ERP; needs VIEW_FINANCIALS"),
        ("includeArchive" = Option<bool>, Query, description = "Also rows moved to the archive (design.md §24.3); needs MANAGE_SETTINGS, and is slower"),
    ),
    responses(
        (status = 200, body = Vec<ledger::InventoryTransaction>, description = "One page of ledger rows; the x-total_count header holds the number matching the filter"),
        (status = 400, description = "A filter is not valid"),
    ),
)]
#[get("/inventory/transactions")]
pub async fn get_inventory_transactions(
    web::Query(query): web::Query<HashMap<String, String>>,
    jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let csv = crate::reports::wants_csv(&query);
    if csv {
        crate::auth::rbac::require(&jwt, crate::auth::rbac::Permission::ViewFinancials)?;
    }
    let include_archive = query.get("includeArchive").is_some_and(|v| v == "true");
    if include_archive {
        crate::auth::rbac::require(&jwt, crate::auth::rbac::Permission::ManageSettings)?;
    }
    let text = |key: &str| query.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let txn_type = text("type").map(|t| t.to_uppercase());
    if let Some(t) = &txn_type {
        if !ledger::txn_type::ALL.contains(&t.as_str()) {
            return Err(ServiceError::BadRequest(format!("type must be one of {}: {t}", ledger::txn_type::ALL.join(", "))).into());
        }
    }
    let day = |key: &str| -> Result<Option<String>, ServiceError> {
        match text(key) {
            Some(v) => chrono::NaiveDate::parse_from_str(&v, "%Y-%m-%d")
                .map(|d| Some(d.format("%Y-%m-%d").to_string()))
                .map_err(|_| ServiceError::BadRequest(format!("{key} must be a date (YYYY-MM-DD): {v}"))),
            None => Ok(None),
        }
    };
    let lot_id = query_i64(&query, "lotId", 0)?;
    let filter = ledger::TransactionFilter {
        warehouse_id: query_i64(&query, "warehouseId", 0)?,
        sku: text("sku"),
        lot_id: (lot_id > 0).then_some(lot_id),
        txn_type,
        from: day("from")?,
        to: day("to")?,
    };
    if csv {
        let found = if include_archive {
            ledger::find_transactions_with_archive(&app_state, &filter, 0, 100_000, 100_000).await
        } else {
            ledger::find_transactions(&app_state.pool, &filter, 0, 100_000).await
        };
        let (rows, _) = found
            .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
        let mut body = crate::reports::csv_row(
            &["Id", "When", "Warehouse", "Type", "SKU", "Lot", "Qty change", "Unit cost", "Extended cost", "From", "To", "Reason", "Ref type", "Ref id"].map(String::from),
        );
        let opt = |v: Option<String>| v.unwrap_or_default();
        for r in rows {
            body.push_str(&crate::reports::csv_row(&[
                r.id.to_string(),
                r.created_at,
                r.warehouse_id.to_string(),
                r.txn_type,
                r.sku,
                r.lot_id.to_string(),
                r.qty_delta.to_string(),
                opt(r.unit_cost.map(|c| format!("{c:.4}"))),
                opt(r.extended_cost.map(|c| format!("{c:.2}"))),
                opt(r.from_storage_name),
                opt(r.to_storage_name),
                opt(r.reason_code),
                opt(r.ref_type),
                opt(r.ref_id.map(|i| i.to_string())),
            ]));
        }
        return Ok(crate::reports::csv_response("inventory-ledger.csv", body));
    }
    let page = query_i64(&query, "page", 0)?.max(0);
    let page_size = query_i64(&query, "pageSize", 50)?;
    if !(1..=500).contains(&page_size) {
        return Err(ServiceError::BadRequest(format!("pageSize must be 1 to 500: {page_size}")).into());
    }
    let found = if include_archive {
        ledger::find_transactions_with_archive(&app_state, &filter, page, page_size, 100_000).await
    } else {
        ledger::find_transactions(&app_state.pool, &filter, page, page_size).await
    };
    let (rows, total) = found
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    Ok(HttpResponse::Ok().append_header(("x-total_count", total)).json(rows))
}

/// A SKU's ledger: stock on hand per warehouse by the ledger and by the lots (they match unless
/// something is wrong), and its latest ledger rows with the running balance after each.
#[utoipa::path(
    tag = "Inventory",
    path = "/api/inventory/{sku}/ledger",
    params(
        ("sku" = String, Path),
        ("warehouseId" = Option<i64>, Query, description = "0 or absent: every warehouse"),
        ("limit" = Option<i64>, Query, description = "Rows to return, 1 to 500, default 100"),
    ),
    responses((status = 200, body = ledger::SkuLedger, description = "The SKU's ledger")),
)]
#[get("/inventory/{sku}/ledger")]
pub async fn get_sku_ledger(
    path: web::Path<String>,
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let limit = query_i64(&query, "limit", 100)?;
    if !(1..=500).contains(&limit) {
        return Err(ServiceError::BadRequest(format!("limit must be 1 to 500: {limit}")).into());
    }
    let ledger = ledger::sku_ledger(&app_state.pool, path.trim(), warehouse_id, limit)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    Ok(HttpResponse::Ok().json(ledger))
}

/// An item's units of measure, largest first (design.md §16.2).
/// An item found by search: for pickers (the web app's item picker, design.md §9).
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ItemMatch {
    pub sku: String,
    pub name: String,
    pub default_uom: Option<String>,
    /// Units in stock (not shipped, expired or removed), in all warehouses or the one asked for
    pub on_hand: i64,
}

/// Items whose SKU or name contains `search` (any case), SKU matches first, at most `limit`
/// (20 by default, 100 at most). With `warehouseId`, on hand counts that warehouse only.
#[utoipa::path(
    get,
    tag = "Inventory",
    path = "/api/items",
    params(
        ("search" = Option<String>, Query, description = "Part of a SKU or name; empty lists the first items by SKU"),
        ("warehouseId" = Option<i64>, Query),
        ("limit" = Option<i64>, Query),
    ),
    responses((status = 200, body = Vec<ItemMatch>, description = "The matching items")),
)]
#[get("/items")]
pub async fn get_items(
    web::Query(query): web::Query<HashMap<String, String>>,
    _jwt: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let search = query.get("search").map(|s| s.trim().to_lowercase()).unwrap_or_default();
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let limit = query_i64(&query, "limit", 20)?.clamp(1, 100);
    let like = format!("%{}%", search.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let items: Vec<ItemMatch> = sqlx::query_as(
        "SELECT i.sku, i.name, i.default_uom,
                CAST(COALESCE((SELECT SUM(l.item_qty) FROM lots l WHERE l.sku = i.sku AND (l.warehouse_id = ? OR ? = 0)
                    AND l.status NOT IN ('SHIPPED', 'EXPIRED', 'REMOVED')), 0) AS INT) AS on_hand
         FROM items i
         WHERE lower(i.sku) LIKE ? ESCAPE '\\' OR lower(i.name) LIKE ? ESCAPE '\\'
         ORDER BY CASE WHEN lower(i.sku) LIKE ? ESCAPE '\\' THEN 0 ELSE 1 END, i.sku
         LIMIT ?",
    )
    .bind(warehouse_id).bind(warehouse_id).bind(&like).bind(&like).bind(&like).bind(limit)
    .fetch_all(&app_state.pool)
    .await
    .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    Ok(HttpResponse::Ok().json(items))
}

#[utoipa::path(
    tag = "Inventory",
    path = "/api/items/{sku}/uoms",
    params(("sku" = String, Path)),
    responses(
        (status = 200, body = Vec<uom::ItemUom>, description = "The item's active units"),
        (status = 404, description = "No such item"),
    ),
)]
#[get("/items/{sku}/uoms")]
pub async fn get_item_uoms(path: web::Path<String>, _jwt: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let sku = path.trim().to_string();
    let mut conn = app_state.pool.acquire().await.map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    let units = uom::units_for(&mut conn, &sku).await.map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    if units.is_empty() {
        return Err(ServiceError::NotFound(format!("Item {sku}")).into());
    }
    Ok(HttpResponse::Ok().json(units))
}

/// Replaces an item's units of measure with this full set: exactly one base unit (holding 1),
/// the others holding 2 or more base units, codes and GTINs unique. Units left out are retired.
/// The base unit can't change once the item has stock. Needs MANAGE_OPERATIONS.
#[utoipa::path(
    tag = "Inventory",
    path = "/api/items/{sku}/uoms",
    params(("sku" = String, Path)),
    request_body = Vec<uom::ItemUomDto>,
    responses(
        (status = 200, body = Vec<uom::ItemUom>, description = "The item's units now"),
        (status = 400, description = "The units aren't valid"),
        (status = 404, description = "No such item"),
        (status = 409, description = "A GTIN belongs to another item, or the base unit would change with stock on hand"),
    ),
)]
#[put("/items/{sku}/uoms")]
pub async fn put_item_uoms(
    path: web::Path<String>,
    web::Json(body): web::Json<Vec<uom::ItemUomDto>>,
    auth: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    crate::auth::rbac::require(&auth, crate::auth::rbac::Permission::ManageOperations)?;
    let mut trans = crate::db::begin_write(&app_state.pool).await.map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    let units = uom::replace_units(&mut trans, path.trim(), body, auth.user_id).await.map_err(ServiceError::from)?;
    trans.commit().await.map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    Ok(HttpResponse::Ok().json(units))
}

/// What a scanned GTIN is: the item and the unit (e.g. a case of 12).
#[utoipa::path(
    tag = "Inventory",
    path = "/api/gtin/{code}",
    params(("code" = String, Path)),
    responses(
        (status = 200, body = uom::GtinMatch, description = "The item and unit"),
        (status = 404, description = "No item has this GTIN"),
    ),
)]
#[get("/gtin/{code}")]
pub async fn get_gtin(path: web::Path<String>, _jwt: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let mut conn = app_state.pool.acquire().await.map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    let found = uom::find_gtin(&mut conn, &path).await.map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    match found {
        Some(found) => Ok(HttpResponse::Ok().json(found)),
        None => Err(ServiceError::NotFound(format!("No item has the GTIN {}", path.trim())).into()),
    }
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_inventory_transactions)
        .service(get_items)
        .service(get_item_uoms)
        .service(put_item_uoms)
        .service(get_gtin)
        .service(get_sku_ledger)
        .service(get_all_inventory)
        .service(get_all_inventory_for_item)
        .service(post_item)
        .service(patch_items);
}
