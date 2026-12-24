//! The reporting API for BI tools (agent_docs/design.md §22.3, agent_docs/reporting-views.md;
//! decision D5).
//!
//! A REPORTING API key reads the documented `rpt_` views page by page, and the live KPIs. Nothing
//! else: the auth extractor refuses it everywhere outside `/api/reporting`. A signed-in user with
//! MANAGE_INTEGRATIONS may read it too, to check what a BI tool will see; other API keys may not.
//! Each key may make `reporting_requests_per_minute` requests a minute (0 = no limit).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use actix_web::{get, web, Error, HttpResponse};
use chrono::{Duration, NaiveDate};
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::{Column, Row, TypeInfo, ValueRef};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{has, Permission, REPORTING};
use crate::common::{query_i64, AppState, FlowError, ServiceError};

/// A documented view: its name, what one row is, its key, and the column `since` reads.
pub struct ViewDef {
    pub name: &'static str,
    pub description: &'static str,
    pub key: &'static str,
    pub since: &'static str,
    pub by_warehouse: bool,
}

const fn v(name: &'static str, description: &'static str, key: &'static str, since: &'static str, by_warehouse: bool) -> ViewDef {
    ViewDef { name, description, key, since, by_warehouse }
}

pub const VIEWS: [ViewDef; 9] = [
    v("rpt_inventory", "A lot on hand (received, stored or picked), with item, location, holds and value", "lot_id", "updated_at", true),
    v("rpt_ledger", "A stock movement in the inventory ledger", "transaction_id", "created_at", true),
    v("rpt_orders", "A customer order, with when the last of it shipped", "order_id", "updated_at", true),
    v("rpt_order_lines", "An order line: ordered, picked and shipped", "order_line_id", "updated_at", true),
    v("rpt_shipments", "A shipping load and what it carried", "load_id", "updated_at", true),
    v("rpt_receipts", "A receipt line: expected against received", "receipt_line_id", "received_at", true),
    v("rpt_tasks", "A floor task: who, how long and its standard", "task_id", "updated_at", true),
    v("rpt_items", "An item in the catalog", "item_id", "updated_at", false),
    v("rpt_locations", "A storage location", "location_id", "updated_at", true),
];

pub const PAGE_SIZE: i64 = 10_000;

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportingColumn {
    pub name: String,
    /// The SQLite declared type (may be empty for computed columns)
    pub data_type: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportingView {
    pub name: String,
    pub description: String,
    /// Rows come in this column's order
    pub key: String,
    /// `since` reads this column
    pub since_column: String,
    pub by_warehouse: bool,
    pub columns: Vec<ReportingColumn>,
}

/// What a BI tool can read (`GET /reporting/$metadata`).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportingMetadata {
    pub page_size: i64,
    pub views: Vec<ReportingView>,
    /// The live KPIs: GET /api/reporting/kpis
    pub kpis: Vec<crate::kpis::KpiDefinition>,
}

/// One page of a view.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportingPage {
    pub view: String,
    pub page: i64,
    pub page_size: i64,
    /// The next page, when this one is full
    pub next_page: Option<i64>,
    #[schema(value_type = Vec<Object>)]
    pub rows: Vec<Map<String, Value>>,
}

fn window() -> &'static Mutex<HashMap<String, (Instant, i64)>> {
    static W: OnceLock<Mutex<HashMap<String, (Instant, i64)>>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Refuses anyone but a reporting key, or a signed-in user with MANAGE_INTEGRATIONS; counts the
/// key's requests in the current minute.
fn admit(app: &AppState, user: &AuthenticatedUser) -> Result<(), Error> {
    match user.api_key_id {
        Some(key) if user.role == REPORTING => {
            let limit = app.get_setting_as_i64_or_default(0, "reporting_requests_per_minute", 60);
            if limit <= 0 {
                return Ok(());
            }
            let mut w = window().lock().unwrap_or_else(|p| p.into_inner());
            let entry = w.entry(format!("{}|{key}", app.tenant)).or_insert((Instant::now(), 0));
            if entry.0.elapsed().as_secs() >= 60 {
                *entry = (Instant::now(), 0);
            }
            entry.1 += 1;
            if entry.1 > limit {
                return Err(ServiceError::TooManyRequests(format!("At most {limit} reporting requests a minute; try again shortly")).into());
            }
            Ok(())
        }
        Some(_) => Err(ServiceError::Forbidden("Only a reporting key may read the reporting API".to_string()).into()),
        None if has(user, Permission::ManageIntegrations) => Ok(()),
        None => Err(ServiceError::Forbidden("You need MANAGE_INTEGRATIONS to read the reporting API".to_string()).into()),
    }
}

pub async fn columns(pool: &sqlx::SqlitePool, view: &str) -> Result<Vec<ReportingColumn>, sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT name, type FROM pragma_table_info(?) ORDER BY cid").bind(view).fetch_all(pool).await?;
    Ok(rows.into_iter().map(|(name, data_type)| ReportingColumn { name, data_type }).collect())
}

/// What the reporting API serves
///
/// Every documented view with its columns, and the KPI definitions.
#[utoipa::path(get, tag = "Reporting", path = "/api/reporting/$metadata", responses((status = 200, body = ReportingMetadata), (status = 403), (status = 429)))]
#[get("/reporting/$metadata")]
pub async fn get_metadata(user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    admit(&app, &user)?;
    let mut views = Vec::new();
    for d in &VIEWS {
        views.push(ReportingView {
            name: d.name.to_string(),
            description: d.description.to_string(),
            key: d.key.to_string(),
            since_column: d.since.to_string(),
            by_warehouse: d.by_warehouse,
            columns: columns(&app.pool, d.name).await.map_err(FlowError::from)?,
        });
    }
    Ok(HttpResponse::Ok().json(ReportingMetadata { page_size: PAGE_SIZE, views, kpis: crate::kpis::service::DEFS.iter().map(Into::into).collect() }))
}

/// The KPIs, for BI tools
///
/// As `GET /api/kpis`: every KPI for a warehouse (0 = all) and range, by day, week or month.
#[utoipa::path(get, tag = "Reporting", path = "/api/reporting/kpis",
    params(("warehouseId" = Option<i64>, Query), ("from" = Option<String>, Query), ("to" = Option<String>, Query), ("grain" = Option<String>, Query)),
    responses((status = 200, body = crate::kpis::KpiReport), (status = 400), (status = 403), (status = 429)))]
#[get("/reporting/kpis")]
pub async fn get_kpis(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    admit(&app, &user)?;
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let day = |k: &str, default: NaiveDate| -> Result<NaiveDate, FlowError> {
        match q.get(k).map(|v| v.trim()).filter(|v| !v.is_empty()) {
            Some(v) => NaiveDate::parse_from_str(v, "%Y-%m-%d").map_err(|_| FlowError::Invalid(format!("{k} must be a date (YYYY-MM-DD)"))),
            None => Ok(default),
        }
    };
    let to = day("to", crate::kpis::service::today(&app, warehouse_id))?;
    let from = day("from", to - Duration::days(29))?;
    let grain = crate::kpis::service::Grain::parse(q.get("grain").map(String::as_str).unwrap_or(""))?;
    let mut conn = app.pool.acquire().await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(crate::kpis::service::report(&app, &mut conn, warehouse_id, from, to, grain, None).await?))
}

fn cell(row: &sqlx::sqlite::SqliteRow, i: usize) -> Value {
    let Ok(raw) = row.try_get_raw(i) else { return Value::Null };
    if raw.is_null() {
        return Value::Null;
    }
    match raw.type_info().name() {
        "INTEGER" | "BOOLEAN" => row.try_get::<i64, _>(i).map(Value::from).unwrap_or(Value::Null),
        "REAL" | "NUMERIC" => row.try_get::<f64, _>(i).map(Value::from).unwrap_or(Value::Null),
        "BLOB" => Value::Null,
        _ => row.try_get::<String, _>(i).map(Value::from).unwrap_or(Value::Null),
    }
}

/// A page of a reporting view
///
/// Up to 10,000 rows of a documented `rpt_` view, in its key's order: `warehouseId` (0 = all),
/// `since` (rows whose `sinceColumn` is at or after a date or time, for incremental loads),
/// `page` from 1, and `format=csv` for a CSV page.
#[utoipa::path(get, tag = "Reporting", path = "/api/reporting/{view}",
    params(("view" = String, Path), ("warehouseId" = Option<i64>, Query), ("since" = Option<String>, Query), ("page" = Option<i64>, Query),
        ("format" = Option<String>, Query, description = "json (default) or csv")),
    responses((status = 200, body = ReportingPage), (status = 400), (status = 403), (status = 404), (status = 429)))]
#[get("/reporting/{view}")]
pub async fn get_view(path: web::Path<String>, web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    admit(&app, &user)?;
    let name = path.into_inner();
    let d = VIEWS.iter().find(|d| d.name == name).ok_or_else(|| FlowError::NotFound(format!("Reporting view {name}")))?;
    let warehouse_id = query_i64(&q, "warehouseId", 0)?;
    let page = query_i64(&q, "page", 1)?.max(1);
    let since = q.get("since").map(|s| s.trim().replace('T', " ").trim_end_matches('Z').to_string()).filter(|s| !s.is_empty());
    if let Some(s) = &since {
        let ok = NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() || chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").is_ok();
        if !ok {
            return Err(FlowError::Invalid("since must be a date or a time (YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ)".to_string()).into());
        }
    }
    let mut sql = format!("SELECT * FROM {} WHERE 1 = 1", d.name);
    if d.by_warehouse {
        sql.push_str(" AND (?1 = 0 OR warehouse_id = ?1)");
    } else {
        sql.push_str(" AND ?1 = ?1");
    }
    sql.push_str(&format!(" AND (?2 IS NULL OR {} >= ?2) ORDER BY {} LIMIT ?3 OFFSET ?4", d.since, d.key));
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(warehouse_id)
        .bind(since)
        .bind(PAGE_SIZE)
        .bind((page - 1) * PAGE_SIZE)
        .fetch_all(&app.pool)
        .await
        .map_err(FlowError::from)?;
    let names: Vec<String> = match rows.first() {
        Some(r) => r.columns().iter().map(|c| c.name().to_string()).collect(),
        None => columns(&app.pool, d.name).await.map_err(FlowError::from)?.into_iter().map(|c| c.name).collect(),
    };
    let objects: Vec<Map<String, Value>> = rows.iter().map(|r| names.iter().enumerate().map(|(i, n)| (n.clone(), cell(r, i))).collect()).collect();
    let next_page = (objects.len() as i64 == PAGE_SIZE).then_some(page + 1);
    if crate::reports::wants_csv(&q) {
        let mut body = crate::reports::csv_row(&names);
        for o in &objects {
            body.push_str(&crate::reports::csv_row(
                &names.iter().map(|n| match &o[n] {
                    Value::Null => String::new(),
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                }).collect::<Vec<_>>(),
            ));
        }
        let mut resp = crate::reports::csv_response(&format!("{}-page-{page}.csv", d.name), body);
        if let Some(n) = next_page {
            resp.headers_mut().insert(actix_web::http::header::HeaderName::from_static("x-next-page"), n.to_string().parse().unwrap());
        }
        return Ok(resp);
    }
    Ok(HttpResponse::Ok().json(ReportingPage { view: d.name.to_string(), page, page_size: PAGE_SIZE, next_page, rows: objects }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    // The fixed paths before `{view}`.
    conf.service(get_metadata).service(get_kpis).service(get_view);
}
