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
use sqlx::{query, query_as, SqlitePool};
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
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkTask {
    /// PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT or YARD_MOVE
    pub kind: String,
    /// `KIND:id`, to skip it in the next request
    pub key: String,
    /// ASSIGNED (claimed, not started) or IN_PROGRESS (started; resume it)
    pub status: String,
    pub title: String,
    pub detail: String,
    pub load_id: Option<i64>,
    pub pallet_id: Option<i64>,
    pub pick_id: Option<i64>,
    /// The stored task (`/tasks/{id}`)
    pub task_id: Option<i64>,
    pub count_id: Option<i64>,
    /// What to scan first: a pallet, lot or storage location
    pub scan_code: Option<String>,
    /// Where to go
    pub location: Option<String>,
    /// CLUSTER: the tote the pick goes into (design.md §17.6)
    pub tote_scan_code: Option<String>,
}

/// The next task for a user from the one queue (agent_docs/design.md §21.1). The tasks named in
/// `skip` (`KIND:taskId` keys) are handed back first, as if skipped on the task itself.
pub async fn next_task(
    user: &AuthenticatedUser,
    warehouse_id: i64,
    kinds: Option<&[String]>,
    skip: &[String],
    zone: Option<&str>,
    app_state: &AppState,
) -> Result<Option<WorkTask>, crate::common::FlowError> {
    use crate::tasks::floor;
    let skip_minutes = app_state.get_setting_as_i64_or_default(warehouse_id, "task_skip_minutes", 10);
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    crate::tasks::service::sync_pick_tasks(&mut trans, user.user_id).await?;
    floor::sync_floor_tasks(&mut trans, Some(warehouse_id), user.user_id).await?;
    trans.commit().await?;
    floor::suggest_putaways(app_state, Some(warehouse_id), 20).await?;
    let mut trans = crate::db::begin_write(&app_state.pool).await?;
    for id in skip.iter().filter_map(|k| k.split_once(':')).filter_map(|(_, id)| id.parse::<i64>().ok()) {
        // A task that is someone else's, finished or in a cart's tote isn't skipped.
        let _ = floor::skip(&mut trans, id, user).await;
    }
    let claimed = floor::next_task(&mut trans, user, warehouse_id, kinds, zone, skip_minutes.max(0)).await?;
    let work = match claimed {
        Some(id) => Some(work_task(&mut trans, id).await?),
        None => None,
    };
    trans.commit().await?;
    Ok(work)
}

/// What the handheld shows for a stored task.
async fn work_task(conn: &mut sqlx::SqliteConnection, id: i64) -> Result<WorkTask, crate::common::FlowError> {
    let t = crate::tasks::floor::find_task(conn, id).await?;
    let mut work = WorkTask {
        kind: t.kind.clone(),
        key: format!("{}:{}", t.kind, t.id),
        status: t.status.clone(),
        title: t.title.clone(),
        detail: String::new(),
        load_id: t.load_id,
        pallet_id: t.pallet_id,
        pick_id: t.pick_id,
        task_id: Some(t.id),
        count_id: t.cycle_count_id,
        scan_code: t.from_scan_code.clone().or(t.pallet_scan_code.clone()),
        location: t.from_location.clone(),
        tote_scan_code: t.tote_scan_code.clone(),
    };
    let reference = t.load_reference.as_deref().filter(|r| !r.is_empty()).map(|r| format!(" ({r})")).unwrap_or_default();
    match t.kind.as_str() {
        "PICK" => {
            let p = crate::tasks::service::find_task(conn, id).await?;
            let due = p.load_expected.map(|d| format!(", due {}", d.format("%Y-%m-%d %H:%M"))).unwrap_or_default();
            let order = match (p.group_orders, &p.order_number) {
                (Some(n), _) if n > 1 => format!(", batch for {n} orders"),
                (_, Some(o)) => format!(", order {o}"),
                _ => String::new(),
            };
            let tote = p.tote_scan_code.as_deref().map(|tote| format!("; put it in tote {tote}")).unwrap_or_default();
            let qty = match p.group_qty {
                Some(total) => total.to_string(),
                None => p.qty_display.clone().unwrap_or_else(|| p.qty.to_string()),
            };
            work.title = format!("Pick {qty} x {}", p.sku);
            work.detail = format!("For load {}{reference}{order}{due}{tote}", p.load_id);
            work.scan_code = p.storage_scan_code.clone().or(p.pallet_scan_code.clone());
            work.location = p.storage_name.clone();
        }
        "RECEIVE" => {
            let (status, dock): (String, Option<String>) =
                query_as("SELECT l.status, d.name FROM loads l LEFT JOIN docks d ON d.id = l.dock_id WHERE l.id = ?").bind(t.load_id).fetch_one(&mut *conn).await?;
            work.detail = format!("Load {}{reference} is {status}", t.load_id.unwrap_or_default());
            work.scan_code = t.pallet_scan_code.clone();
            work.location = dock;
        }
        "PUTAWAY" => {
            work.detail = format!("Received {}", t.created_at.map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default());
            work.scan_code = t.pallet_scan_code.clone();
            // The suggested location; the worker may choose another
            work.location = t.to_location.clone();
        }
        "YARD_MOVE" => {
            // The destination is what the jockey scans to confirm (design.md §19.3)
            work.detail = format!("Trailer {} from {} to {}", t.trailer_number.clone().unwrap_or_default(),
                t.trailer_from.clone().unwrap_or_else(|| "where it is".to_string()), t.to_location.clone().unwrap_or_default());
            work.scan_code = t.to_scan_code.clone();
            work.location = t.to_location.clone();
        }
        "COUNT" => {
            work.detail = format!("Due {}", t.due_at.map(|d| (d - chrono::Duration::days(1)).format("%Y-%m-%d").to_string()).unwrap_or_default());
        }
        _ => {
            // MOVE and REPLENISH: from where to where
            work.scan_code = t.from_scan_code.clone().or(t.pallet_scan_code.clone()).or(t.lot_scan_code.clone());
            work.detail = format!("From {} to {}", t.from_location.clone().unwrap_or_else(|| "its pallet".to_string()), t.to_location.clone().unwrap_or_default());
        }
    }
    Ok(work)
}

fn list(q: &HashMap<String, String>, name: &str) -> Vec<String> {
    q.get(name).map(|v| v.split(',').map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

/// The next piece of floor work, of any kind, claimed for the caller
#[utoipa::path(
    get, tag = "Mobile", path = "/api/mobile/tasks/next",
    params(
        ("warehouseId" = i64, Query, description = "The warehouse"),
        ("kinds" = Option<String>, Query, description = "Only these kinds, comma-separated: PICK, MOVE, REPLENISH, RECEIVE, PUTAWAY, COUNT, YARD_MOVE"),
        ("skip" = Option<String>, Query, description = "Task keys to skip first, comma-separated (e.g. PICK:12); same as PUT /tasks/{id}/skip"),
        ("zone" = Option<String>, Query, description = "Only claim open tasks in this storage region (zone picking)"),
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
    let task = next_task(&user, warehouse_id, (!kinds.is_empty()).then_some(kinds.as_slice()), &skip, zone, &app).await?;
    Ok(match task {
        Some(task) => HttpResponse::Ok().json(task),
        None => HttpResponse::NoContent().finish(),
    })
}
