//! Receiving with discrepancies (agent_docs/design.md §19.2): unexpected stock, pallet photos,
//! the receipt report and its email, vendor accuracy, and a load's or vendor's report settings.
//! Counted receipts are `PUT /api/loads/{load_id}/receive/{pallet_id}` in `loads`.

pub mod service;

use std::collections::HashMap;

use actix_web::{get, post, put, web, Error, HttpRequest, HttpResponse};
use log::info;
use serde::Deserialize;
use sqlx::{query, query_scalar};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{self, Permission};
use crate::common::{AppState, FlowError};
use crate::dto::CreateResponseDto;

use service::*;

/// Record stock that wasn't on the ASN
///
/// Receives it onto a new pallet of the open receiving load (RECEIVE rows, reason UNEXPECTED);
/// it shows on the receipt report. The item must exist. Floor work.
#[utoipa::path(
    post, tag = "Receiving", path = "/api/loads/{id}/extras", params(("id" = i64, Path, description = "Id of the receiving load")), request_body = ExtraDto,
    responses(
        (status = 200, body = ExtraResult),
        (status = 400, description = "Not an open receiving load, an unknown SKU, a bad quantity or missing serials"),
        (status = 403),
        (status = 404),
        (status = 409, description = "The pallet scan code is in use"),
    ),
)]
#[post("/loads/{id}/extras")]
pub async fn post_extra(path: web::Path<i64>, web::Json(body): web::Json<ExtraDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require_floor(&user, &app.pool).await?;
    let load_id = path.into_inner();
    let (extra, holds) = receive_extra(&app, load_id, &body, user.user_id).await?;
    for hold in holds {
        crate::quality::service::after_placed(&app, hold).await?;
    }
    info!("User {} received {} {} not on the ASN of load {load_id} (pallet {})", user.user_id, body.qty, body.sku.trim(), extra.pallet_scan_code);
    crate::integrations::emit(&app, crate::integrations::event::PALLET_RECEIVED, serde_json::json!({ "loadId": load_id, "palletId": extra.pallet_id, "lotsReceived": 1, "unexpected": true }));
    Ok(HttpResponse::Ok().json(extra))
}

fn content_type(req: &HttpRequest) -> String {
    req.headers()
        .get(actix_web::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(';').next().unwrap_or_default().trim().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Attach a photo to a received pallet
///
/// JPEG, PNG or WebP, at most 5 MB; replaces any earlier one. It is listed on the receipt
/// report. Floor work.
#[utoipa::path(put, tag = "Receiving", path = "/api/loads/{load_id}/receive/{pallet_id}/photo",
    params(("load_id" = i64, Path), ("pallet_id" = i64, Path)),
    request_body(content = Vec<u8>, content_type = "image/jpeg", description = "The photo"),
    responses((status = 200, body = CreateResponseDto), (status = 400), (status = 403), (status = 404)))]
pub async fn put_receipt_photo(path: web::Path<(i64, i64)>, req: HttpRequest, body: web::Bytes, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require_floor(&user, &app.pool).await?;
    let (load_id, pallet_id) = path.into_inner();
    if body.len() > crate::maintenance::MAX_PHOTO_BYTES {
        return Err(FlowError::Invalid("The photo is over 5 MB".to_string()).into());
    }
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    save_photo(&mut conn, load_id, pallet_id, &content_type(&req), &body, user.user_id).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: pallet_id, message: "Photo saved".to_string() }))
}

#[utoipa::path(get, tag = "Receiving", path = "/api/loads/{load_id}/receive/{pallet_id}/photo",
    params(("load_id" = i64, Path), ("pallet_id" = i64, Path)),
    responses((status = 200, content_type = "image/jpeg", description = "The photo"), (status = 404)))]
#[get("/loads/{load_id}/receive/{pallet_id}/photo")]
pub async fn get_receipt_photo(path: web::Path<(i64, i64)>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let (load_id, pallet_id) = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    let (content_type, data) = find_photo(&mut conn, load_id, pallet_id).await?;
    Ok(HttpResponse::Ok().content_type(content_type).insert_header(("Cache-Control", "private, no-store")).body(data))
}

/// A load's receipt report
///
/// Made when a receiving load is completed: per pallet and lot, expected, received, damaged,
/// short and over, the stock that wasn't on the ASN, the photos, and whether the vendor was
/// emailed. `format=csv` gives CSV, `format=html` a printable page.
#[utoipa::path(get, tag = "Receiving", path = "/api/loads/{id}/receipt-report",
    params(("id" = i64, Path), ("format" = Option<String>, Query, description = "json (default), csv or html")),
    responses((status = 200, body = ReceiptReport), (status = 404, description = "No such load, or it isn't completed")))]
#[get("/loads/{id}/receipt-report")]
pub async fn get_receipt_report(
    path: web::Path<i64>,
    web::Query(q): web::Query<HashMap<String, String>>,
    _user: AuthenticatedUser,
    app: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let load_id = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    let report = find_report(&mut conn, &app, load_id).await?;
    Ok(match q.get("format").map(|f| f.to_ascii_lowercase()).as_deref() {
        Some("csv") => HttpResponse::Ok()
            .content_type("text/csv; charset=utf-8")
            .insert_header(("Content-Disposition", format!("attachment; filename=\"receipt-{load_id}.csv\"")))
            .body(to_csv(&report)),
        Some("html") => HttpResponse::Ok().content_type("text/html; charset=utf-8").body(to_html(&report)),
        _ => HttpResponse::Ok().json(report),
    })
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportStatusDto {
    /// OPEN, SENT or ACKNOWLEDGED (the vendor accepted it)
    pub status: String,
    #[serde(default)]
    pub note: Option<String>,
}

/// Set a receipt report's status
///
/// ACKNOWLEDGED resolves its RECEIPT_DISCREPANCY exception. MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Receiving", path = "/api/loads/{id}/receipt-report", params(("id" = i64, Path)), request_body = ReportStatusDto,
    responses((status = 200, body = ReceiptReport), (status = 400), (status = 403), (status = 404)))]
#[put("/loads/{id}/receipt-report")]
pub async fn put_receipt_report(path: web::Path<i64>, web::Json(body): web::Json<ReportStatusDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageOperations)?;
    let load_id = path.into_inner();
    set_status(&app, load_id, &body.status, body.note.as_deref(), user.user_id).await?;
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(find_report(&mut conn, &app, load_id).await?))
}

/// Email a receipt report to the vendor now
///
/// To the vendor's receiving-report address, else its contact email; needs SMTP_URL. A failure
/// is retried in the background. MANAGE_OPERATIONS.
#[utoipa::path(post, tag = "Receiving", path = "/api/loads/{id}/receipt-report/send", params(("id" = i64, Path)),
    responses(
        (status = 200, body = ReceiptReport),
        (status = 400, description = "No vendor, no address, or email isn't set up"),
        (status = 403),
        (status = 404),
        (status = 502, description = "The mail server refused or failed; it will be retried"),
    ))]
#[post("/loads/{id}/receipt-report/send")]
pub async fn post_send_receipt_report(path: web::Path<i64>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageOperations)?;
    let load_id = path.into_inner();
    let to = send_now(&app, load_id, user.user_id).await?;
    info!("User {} emailed the receipt report of load {load_id} to {to}", user.user_id);
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(find_report(&mut conn, &app, load_id).await?))
}

fn query_i64(q: &HashMap<String, String>, key: &str) -> Result<Option<i64>, FlowError> {
    match q.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => v.parse::<i64>().map(Some).map_err(|_| FlowError::Invalid(format!("{key} must be a number"))),
    }
}

fn query_day(q: &HashMap<String, String>, key: &str) -> Result<Option<String>, FlowError> {
    match q.get(key).map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").map(|d| Some(d.to_string())).map_err(|_| FlowError::Invalid(format!("{key} is a day, YYYY-MM-DD"))),
    }
}

/// Receipt reports
///
/// Newest first, at most 500.
#[utoipa::path(get, tag = "Receiving", path = "/api/receipt-reports",
    params(
        ("warehouseId" = Option<i64>, Query), ("vendorId" = Option<i64>, Query),
        ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"), ("to" = Option<String>, Query, description = "Last day"),
        ("discrepancyOnly" = Option<bool>, Query),
    ),
    responses((status = 200, body = Vec<ReceiptReportSummary>), (status = 400)))]
#[get("/receipt-reports")]
pub async fn get_receipt_reports(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let f = ReportFilter {
        warehouse_id: query_i64(&q, "warehouseId")?,
        vendor_id: query_i64(&q, "vendorId")?,
        from: query_day(&q, "from")?,
        to: query_day(&q, "to")?,
        discrepancy_only: q.get("discrepancyOnly").is_some_and(|v| v == "true" || v == "1"),
    };
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(find_reports(&mut conn, &f).await?))
}

/// Vendor accuracy
///
/// Per vendor and month (by receipt): shipments and lines received as expected, and units
/// expected, received, short, over, damaged and not on the ASN.
#[utoipa::path(get, tag = "Receiving", path = "/api/receipt-reports/vendor-accuracy",
    params(("warehouseId" = Option<i64>, Query), ("from" = Option<String>, Query, description = "First day (YYYY-MM-DD, UTC)"), ("to" = Option<String>, Query)),
    responses((status = 200, body = Vec<VendorAccuracy>), (status = 400)))]
#[get("/receipt-reports/vendor-accuracy")]
pub async fn get_vendor_accuracy(web::Query(q): web::Query<HashMap<String, String>>, _user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let (from, to) = (query_day(&q, "from")?, query_day(&q, "to")?);
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(vendor_accuracy(&mut conn, query_i64(&q, "warehouseId")?, from.as_deref(), to.as_deref()).await?))
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadVendorDto {
    /// A vendor company, or null to clear
    pub vendor_company_id: Option<i64>,
}

/// Set a receiving load's vendor
///
/// Its receipt report goes to that vendor. MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Receiving", path = "/api/loads/{id}/vendor", params(("id" = i64, Path)), request_body = LoadVendorDto,
    responses((status = 200, body = CreateResponseDto), (status = 400, description = "Not a vendor, or not a receiving load"), (status = 403), (status = 404)))]
#[put("/loads/{id}/vendor")]
pub async fn put_load_vendor(path: web::Path<i64>, web::Json(body): web::Json<LoadVendorDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    let kind: Option<String> = query_scalar("SELECT load_type FROM loads WHERE id = ? AND active").bind(id).fetch_optional(&mut *conn).await.map_err(FlowError::from)?;
    match kind.as_deref() {
        None => return Err(FlowError::NotFound(format!("Load {id}")).into()),
        Some(k) if k != crate::loads::status::RECEIVING => return Err(FlowError::Invalid("Only a receiving load has a vendor".to_string()).into()),
        _ => {}
    }
    if let Some(v) = body.vendor_company_id {
        check_vendor(&mut conn, v).await?;
    }
    query("UPDATE loads SET vendor_company_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(body.vendor_company_id)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await
        .map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: if body.vendor_company_id.is_some() { "Vendor set" } else { "Vendor cleared" }.to_string() }))
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportEmailDto {
    /// Where the vendor wants receipt reports, or null to use its contact email
    pub receiving_report_email: Option<String>,
}

/// Set where a vendor's receipt reports go
///
/// For a vendor's returns or claims desk; without it, reports go to the contact email.
/// MANAGE_OPERATIONS.
#[utoipa::path(put, tag = "Receiving", path = "/api/companies/{id}/receiving-report-email", params(("id" = i64, Path)), request_body = ReportEmailDto,
    responses((status = 200, body = CreateResponseDto), (status = 400, description = "Not an email address, or not a vendor"), (status = 403), (status = 404)))]
#[put("/companies/{id}/receiving-report-email")]
pub async fn put_report_email(path: web::Path<i64>, web::Json(body): web::Json<ReportEmailDto>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require(&user, Permission::ManageOperations)?;
    let id = path.into_inner();
    let email = body.receiving_report_email.as_deref().map(str::trim).filter(|e| !e.is_empty());
    if email.is_some_and(|e| !crate::notifications::is_email(e) || e.len() > 256) {
        return Err(FlowError::Invalid("That isn't an email address".to_string()).into());
    }
    let vendor: Option<bool> = query_scalar("SELECT is_vendor FROM companies WHERE id = ? AND active").bind(id).fetch_optional(&app.pool).await.map_err(FlowError::from)?;
    match vendor {
        None => return Err(FlowError::NotFound(format!("Company {id}")).into()),
        Some(false) => return Err(FlowError::Invalid(format!("Company {id} isn't a vendor")).into()),
        Some(true) => {}
    }
    query("UPDATE companies SET receiving_report_email = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(email)
        .bind(user.user_id)
        .bind(id)
        .execute(&app.pool)
        .await
        .map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Saved".to_string() }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(post_extra)
        // The GET first: a resource with only PUT would answer 405 to it.
        .service(get_receipt_photo)
        .service(
            web::resource("/loads/{load_id}/receive/{pallet_id}/photo")
                .app_data(web::PayloadConfig::new(crate::maintenance::MAX_PHOTO_BYTES))
                .route(web::put().to(put_receipt_photo)),
        )
        .service(get_receipt_report)
        .service(put_receipt_report)
        .service(post_send_receipt_report)
        .service(get_vendor_accuracy)
        .service(get_receipt_reports)
        .service(put_load_vendor)
        .service(put_report_email);
}
