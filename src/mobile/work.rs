//! Mobile hardening (agent_docs/design.md §15.8): the "Get next task" work queue, and safe replay
//! of requests queued on a device while it was offline.
//!
//! Replay: a device sends `X-Device-Id` and a fresh `X-Client-Request-Id` (a UUID) with each
//! POST, PUT or PATCH. The first answer that isn't a server error is saved; sending the same pair
//! again returns the saved answer (with `X-Replayed: true`) instead of doing the work twice. Saved
//! answers are kept for 7 days.

use std::collections::HashMap;

use actix_web::body::{to_bytes, BoxBody, MessageBody};
use actix_web::dev::{ServiceRequest, ServiceResponse};
use actix_web::http::{header, Method, StatusCode};
use actix_web::middleware::Next;
use actix_web::{get, web, Error, HttpMessage, HttpResponse};
use serde::Serialize;
use sqlx::{query, query_as, FromRow, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac;
use crate::common::{query_i64, AppState, ServiceError};

pub const DEVICE_HEADER: &str = "x-device-id";
pub const REQUEST_ID_HEADER: &str = "x-client-request-id";
pub const REPLAYED_HEADER: &str = "x-replayed";
const KEEP_DAYS: i64 = 7;

fn header_value(req: &ServiceRequest, name: &str) -> Option<String> {
    req.headers().get(name).and_then(|v| v.to_str().ok()).map(|v| v.trim().to_string()).filter(|v| !v.is_empty() && v.len() <= 256)
}

/// Middleware for the `/api` scope (inside tenant selection, so it uses the tenant's database).
pub async fn replay(req: ServiceRequest, next: Next<impl MessageBody + 'static>) -> Result<ServiceResponse<BoxBody>, Error> {
    let writes = matches!(*req.method(), Method::POST | Method::PUT | Method::PATCH);
    let key = match (writes, header_value(&req, DEVICE_HEADER), header_value(&req, REQUEST_ID_HEADER)) {
        (true, Some(device), Some(id)) if id.len() <= 64 => Some((device, id)),
        _ => None,
    };
    let state = req.app_data::<web::Data<AppState>>().cloned();
    let (Some((device, request_id)), Some(state)) = (key, state) else {
        return Ok(next.call(req).await?.map_into_boxed_body());
    };

    let saved: Option<(i64, Option<String>)> =
        query_as("SELECT status_code, response FROM mobile_requests WHERE device_id = ? AND client_request_id = ?")
            .bind(&device)
            .bind(&request_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|e| ServiceError::InternalServerError(e.to_string()))?;
    if let Some((status, body)) = saved {
        log::info!("Replayed request {request_id} from device {device}");
        let status = StatusCode::from_u16(status as u16).unwrap_or(StatusCode::OK);
        let response = HttpResponse::build(status)
            .insert_header((header::CONTENT_TYPE, "application/json"))
            .insert_header((REPLAYED_HEADER, "true"))
            .body(body.unwrap_or_default());
        return Ok(req.into_response(response));
    }

    let response = next.call(req).await?;
    let status = response.status();
    if status.is_server_error() {
        return Ok(response.map_into_boxed_body());
    }
    let user_id = response.request().extensions().get::<i64>().copied().unwrap_or_default();
    let (http_req, http_res) = response.into_parts();
    let (http_res, body) = http_res.into_parts();
    let bytes = to_bytes(body).await.map_err(|_| ServiceError::InternalServerError("Couldn't read the response".to_string()))?;
    if let Err(e) = query(sqlx::AssertSqlSafe(format!("{} VALUES (?, ?, ?, ?, ?)", crate::sql::insert_ignore("mobile_requests (device_id, client_request_id, user_id, status_code, response)"))))
        .bind(&device)
        .bind(&request_id)
        .bind(user_id)
        .bind(status.as_u16() as i64)
        .bind(String::from_utf8_lossy(&bytes).to_string())
        .execute(&state.pool)
        .await
    {
        log::warn!("Couldn't save request {request_id} from device {device}: {e}");
    }
    Ok(ServiceResponse::new(http_req, http_res.set_body(BoxBody::new(bytes))))
}

/// Forgets saved answers older than a week. Run by the rules engine.
pub async fn prune_requests(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    Ok(query(sqlx::AssertSqlSafe(format!("DELETE FROM mobile_requests WHERE created_at < {}", crate::sql::ago(KEEP_DAYS, "days"))))
        .execute(pool)
        .await?
        .rows_affected())
}

// ------------------------------------------------------------------------------ work queue

/// A piece of floor work.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkTask {
    /// PICK, RECEIVE, PUTAWAY or COUNT
    pub kind: String,
    /// `KIND:id`, to skip it in the next request
    pub key: String,
    pub title: String,
    pub detail: String,
    pub load_id: Option<i64>,
    pub pallet_id: Option<i64>,
    pub pick_id: Option<i64>,
    /// The stored pick task (`/pick-tasks/{id}`), for PICK
    #[sqlx(default)]
    pub task_id: Option<i64>,
    pub count_id: Option<i64>,
    /// What to scan first: a pallet, lot or storage location
    pub scan_code: Option<String>,
    /// Where to go
    pub location: Option<String>,
    /// CLUSTER: the tote the pick goes into (design.md §17.6)
    #[sqlx(default)]
    pub tote_scan_code: Option<String>,
}

/// The kinds, in the order each role works them. Shipping deadlines first by default.
fn order_for(role: &str) -> &'static [&'static str] {
    match role {
        "receiver" => &["RECEIVE", "PUTAWAY", "COUNT", "PICK"],
        "picker" => &["PICK", "COUNT", "PUTAWAY", "RECEIVE"],
        _ => &["PICK", "RECEIVE", "PUTAWAY", "COUNT"],
    }
}

fn kind_sql(kind: &str) -> &'static str {
    match kind {
        "RECEIVE" => "SELECT 'RECEIVE' AS kind, 'RECEIVE:' || pa.id AS key,
                'Receive pallet ' || pa.scan_code AS title,
                'Load ' || l.id || COALESCE(' (' || NULLIF(l.reference_number, '') || ')', '') || ' is ' || l.status AS detail,
                l.id AS load_id, pa.id AS pallet_id, NULL AS pick_id, NULL AS count_id, pa.scan_code AS scan_code, d.name AS location
            FROM pallets pa JOIN loads l ON l.id = pa.load_id LEFT JOIN docks d ON d.id = l.dock_id
            WHERE l.load_type = 'RECEIVING' AND l.active AND l.warehouse_id = ? AND l.status IN ('AT_DOCK', 'UNLOADING')
              AND EXISTS (SELECT 1 FROM lots WHERE lots.pallet_id = pa.id AND lots.status = 'INCOMING')
            ORDER BY datetime(l.expected_delivery), pa.id",
        "PUTAWAY" => "SELECT 'PUTAWAY' AS kind, 'PUTAWAY:' || pa.id AS key,
                'Put away pallet ' || pa.scan_code AS title,
                'Received ' || MIN(lo.updated_at) AS detail,
                pa.load_id AS load_id, pa.id AS pallet_id, NULL AS pick_id, NULL AS count_id, pa.scan_code AS scan_code, NULL AS location
            FROM pallets pa JOIN lots lo ON lo.pallet_id = pa.id
            WHERE lo.status = 'RECEIVED' AND lo.storage_id IS NULL AND lo.warehouse_id = ?
            GROUP BY pa.id ORDER BY MIN(lo.updated_at), pa.id",
        _ => "SELECT 'COUNT' AS kind, 'COUNT:' || c.id AS key,
                'Count ' || s.name AS title,
                'Scheduled for ' || c.scheduled_for AS detail,
                NULL AS load_id, NULL AS pallet_id, NULL AS pick_id, c.id AS count_id, s.scan_code AS scan_code, s.name AS location
            FROM cycle_counts c JOIN storage_space s ON s.id = c.storage_id
            WHERE c.status = 'PENDING' AND c.active AND c.warehouse_id = ? AND c.scheduled_for <= date('now')
            ORDER BY c.scheduled_for, c.id",
    }
}

/// The next task for a user, skipping the given keys. Picks are stored tasks, claimed for the
/// user (design.md §17.3); the other kinds are worked out when asked for.
pub async fn next_task(
    user: &AuthenticatedUser,
    warehouse_id: i64,
    kinds: Option<&[String]>,
    skip: &[String],
    zone: Option<&str>,
    pool: &SqlitePool,
) -> Result<Option<WorkTask>, crate::common::FlowError> {
    for kind in order_for(&user.role) {
        if kinds.is_some_and(|k| !k.iter().any(|x| x == kind)) {
            continue;
        }
        if *kind == "PICK" {
            let skipped: Vec<i64> = skip.iter().filter_map(|k| k.strip_prefix("PICK:")).filter_map(|id| id.parse().ok()).collect();
            let mut trans = pool.begin().await?;
            let claimed = crate::tasks::service::next_pick_task(&mut trans, user.user_id, warehouse_id, &skipped, zone).await?;
            let task = match claimed {
                Some(id) => Some(crate::tasks::service::find_task(&mut trans, id).await?),
                None => None,
            };
            trans.commit().await?;
            if let Some(t) = task {
                let due = t.load_expected.map(|d| format!(", due {}", d.format("%Y-%m-%d %H:%M"))).unwrap_or_default();
                let reference = t.load_reference.as_deref().filter(|r| !r.is_empty()).map(|r| format!(" ({r})")).unwrap_or_default();
                let order = match (t.group_orders, &t.order_number) {
                    (Some(n), _) if n > 1 => format!(", batch for {n} orders"),
                    (_, Some(o)) => format!(", order {o}"),
                    _ => String::new(),
                };
                let tote = t.tote_scan_code.as_deref().map(|tote| format!("; put it in tote {tote}")).unwrap_or_default();
                let qty = match t.group_qty {
                    Some(total) => total.to_string(),
                    None => t.qty_display.clone().unwrap_or_else(|| t.qty.to_string()),
                };
                return Ok(Some(WorkTask {
                    kind: "PICK".to_string(),
                    key: format!("PICK:{}", t.id),
                    title: format!("Pick {qty} x {}", t.sku),
                    detail: format!("For load {}{reference}{order}{due}{tote}", t.load_id),
                    load_id: Some(t.load_id),
                    pallet_id: None,
                    pick_id: Some(t.pick_id),
                    task_id: Some(t.id),
                    count_id: None,
                    scan_code: t.storage_scan_code.clone().or(t.pallet_scan_code.clone()),
                    location: t.storage_name.clone(),
                    tote_scan_code: t.tote_scan_code.clone(),
                }));
            }
            continue;
        }
        // Few enough rows per kind that skipping in Rust is simpler than building SQL.
        let tasks: Vec<WorkTask> = query_as(sqlx::AssertSqlSafe(format!("{} LIMIT 200", kind_sql(kind)))).bind(warehouse_id).fetch_all(pool).await?;
        if let Some(task) = tasks.into_iter().find(|t| !skip.contains(&t.key)) {
            return Ok(Some(task));
        }
    }
    Ok(None)
}

fn list(q: &HashMap<String, String>, name: &str) -> Vec<String> {
    q.get(name).map(|v| v.split(',').map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

/// The next piece of floor work: a pick, a pallet to receive or put away, or a count
#[utoipa::path(
    get, tag = "Mobile", path = "/api/mobile/tasks/next",
    params(
        ("warehouseId" = i64, Query, description = "The warehouse"),
        ("kinds" = Option<String>, Query, description = "Only these kinds, comma-separated: PICK, RECEIVE, PUTAWAY, COUNT"),
        ("skip" = Option<String>, Query, description = "Task keys to skip, comma-separated (e.g. PICK:12)"),
        ("zone" = Option<String>, Query, description = "Only claim open picks in this storage region (zone picking)"),
    ),
    responses((status = 200, body = WorkTask), (status = 204, description = "Nothing to do"), (status = 403)),
)]
#[get("/mobile/tasks/next")]
pub async fn get_next_task(web::Query(q): web::Query<HashMap<String, String>>, user: AuthenticatedUser, app: web::Data<AppState>) -> Result<HttpResponse, Error> {
    rbac::require_floor(&user, &app.pool).await?;
    let warehouse_id = query_i64(&q, "warehouseId", 1)?;
    let kinds = list(&q, "kinds");
    let skip = list(&q, "skip");
    let zone = q.get("zone").map(|z| z.trim()).filter(|z| !z.is_empty());
    let task = next_task(&user, warehouse_id, (!kinds.is_empty()).then_some(kinds.as_slice()), &skip, zone, &app.pool).await?;
    Ok(match task {
        Some(task) => HttpResponse::Ok().json(task),
        None => HttpResponse::NoContent().finish(),
    })
}
