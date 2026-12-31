//! The landing page's KPIs (agent_docs/design.md §14.4). "Today" is the current UTC date,
//! like the rest of the app (known-issues KI-43).

use std::collections::HashMap;

use actix_web::{get, web, Error, HttpResponse};
use serde::Serialize;
use sqlx::{query_as, query_scalar, FromRow, SqlitePool};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{query_i64, AppState, FlowError};
use crate::exceptions::ExceptionCode;

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CodeCount {
    pub code: i32,
    pub name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionKpis {
    /// Open (NEW) exceptions at level 0
    pub errors: i64,
    /// Open exceptions at level 1
    pub warnings: i64,
    pub by_code: Vec<CodeCount>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LoadKpis {
    /// Loads expected today
    pub total: i64,
    pub completed: i64,
    pub cancelled: i64,
    /// Neither completed nor cancelled
    pub open: i64,
    /// Open and past their expected time
    pub late: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DockKpis {
    pub total: i64,
    /// Docks with a load at them (at the dock, unloading or loading)
    pub occupied: i64,
    pub utilization_pct: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct InventoryKpis {
    /// Units received or stored
    pub units: i64,
    pub lots: i64,
    /// In-stock lots whose best-by date is within `best_by_date_warning_days`
    pub near_expiry: i64,
    /// In-stock lots past their best-by date
    pub expired: i64,
    /// Items with an open low-stock exception
    pub low_stock_items: i64,
    /// Pallets received but not put away
    pub awaiting_putaway: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WorkerKpis {
    /// Workers assigned to a shift running now
    pub on_shift: i64,
    /// Users clocked in now
    pub clocked_in: i64,
    /// Clocked in with a task in progress or on indirect work
    pub busy: i64,
    /// Clocked in with nothing going on (design.md §21.2)
    pub idle: i64,
}

/// Open floor work by kind (design.md §21.1).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TaskKindKpis {
    pub kind: String,
    /// Waiting in the queue or for the worker it is assigned to
    pub waiting: i64,
    pub in_progress: i64,
    /// Live and past their due time
    pub late: i64,
    /// Minutes the oldest waiting task has waited
    pub oldest_minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CycleCountKpis {
    pub pending: i64,
    /// Pending counts scheduled for today or earlier
    pub due: i64,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingLoad {
    pub id: i64,
    pub load_type: String,
    pub status: String,
    pub reference_number: Option<String>,
    pub dock_name: Option<String>,
    pub expected_delivery: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecentException {
    pub id: i64,
    pub warehouse_id: i64,
    pub level: i32,
    pub code: i32,
    pub message: String,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Returns work in hand (KI-128)
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReturnKpis {
    /// RMAs open or partly received
    pub open_rmas: i64,
    /// Returned lots waiting for a disposition decision
    pub awaiting_disposition: i64,
    /// Recalls in force (active or recovering), the warehouse's and every warehouse's
    pub recalls: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub warehouse_id: i64,
    pub exceptions: ExceptionKpis,
    pub inbound: LoadKpis,
    pub outbound: LoadKpis,
    pub docks: DockKpis,
    pub inventory: InventoryKpis,
    pub workers: WorkerKpis,
    pub cycle_counts: CycleCountKpis,
    pub returns: ReturnKpis,
    /// Open tasks of each kind that has any
    pub tasks: Vec<TaskKindKpis>,
    /// The next open loads, soonest first
    pub upcoming_loads: Vec<UpcomingLoad>,
    /// The latest open exceptions
    pub recent_exceptions: Vec<RecentException>,
}

async fn count(sql: &str, warehouse_id: i64, pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    query_scalar(sqlx::AssertSqlSafe(sql.to_string())).bind(warehouse_id).bind(warehouse_id).fetch_one(pool).await
}

/// Loads expected during `[day_start, day_end)`, the warehouse's local day.
async fn load_kpis(load_type: &str, warehouse_id: i64, day: &(String, String), pool: &SqlitePool) -> Result<LoadKpis, sqlx::Error> {
    query_as("SELECT COUNT(*) AS total,
            COALESCE(SUM(status = 'COMPLETED'), 0) AS completed,
            COALESCE(SUM(status = 'CANCELLED'), 0) AS cancelled,
            COALESCE(SUM(status NOT IN ('COMPLETED', 'CANCELLED')), 0) AS open,
            COALESCE(SUM(status NOT IN ('COMPLETED', 'CANCELLED') AND datetime(expected_delivery) < datetime('now')), 0) AS late
        FROM loads
        WHERE active AND load_type = ? AND (? = 0 OR warehouse_id = ?)
          AND datetime(expected_delivery) >= datetime(?) AND datetime(expected_delivery) < datetime(?)")
        .bind(load_type)
        .bind(warehouse_id)
        .bind(warehouse_id)
        .bind(&day.0)
        .bind(&day.1)
        .fetch_one(pool)
        .await
}

pub async fn build_dashboard(warehouse_id: i64, app_state: &AppState) -> Result<Dashboard, sqlx::Error> {
    let pool = &app_state.pool;
    let w = warehouse_id;
    // "Today" is the warehouse's local day (all warehouses: the global time_zone).
    let (today, day_start, day_end) = crate::common::local_today(app_state, w, chrono::Utc::now());
    let day = (day_start, day_end);

    let by_code: Vec<(i32, i64)> = query_as("SELECT code, COUNT(*) FROM exceptions
        WHERE status = 'NEW' AND active AND (? = 0 OR warehouse_id = ?) GROUP BY code ORDER BY COUNT(*) DESC")
        .bind(w)
        .bind(w)
        .fetch_all(pool)
        .await?;
    let exceptions = ExceptionKpis {
        errors: count("SELECT COUNT(*) FROM exceptions WHERE status = 'NEW' AND active AND level = 0 AND (? = 0 OR warehouse_id = ?)", w, pool).await?,
        warnings: count("SELECT COUNT(*) FROM exceptions WHERE status = 'NEW' AND active AND level = 1 AND (? = 0 OR warehouse_id = ?)", w, pool).await?,
        by_code: by_code
            .into_iter()
            .map(|(code, count)| CodeCount {
                code,
                name: ExceptionCode::from_i32(code).map(|c| c.name().to_string()).unwrap_or_else(|| format!("CODE_{code}")),
                count,
            })
            .collect(),
    };

    let total_docks = count("SELECT COUNT(*) FROM docks WHERE active AND (? = 0 OR warehouse_id = ?)", w, pool).await?;
    let occupied = count(
        "SELECT COUNT(DISTINCT d.id) FROM docks d JOIN loads l ON l.dock_id = d.id
         WHERE d.active AND l.active AND l.status IN ('AT_DOCK', 'UNLOADING', 'LOADING') AND (? = 0 OR d.warehouse_id = ?)",
        w,
        pool,
    )
    .await?;

    let warning_days = app_state.get_setting_as_i64_or_default(w, "best_by_date_warning_days", 7);
    let near_expiry: i64 = query_scalar(
        "SELECT COUNT(*) FROM lots WHERE active AND status IN ('RECEIVED', 'STORED') AND (? = 0 OR warehouse_id = ?)
           AND item_best_by_date IS NOT NULL AND datetime(item_best_by_date) > datetime('now')
           AND datetime(item_best_by_date) <= datetime('now', '+' || ? || ' days')",
    )
    .bind(w)
    .bind(w)
    .bind(warning_days)
    .fetch_one(pool)
    .await?;
    let inventory = InventoryKpis {
        units: count("SELECT COALESCE(SUM(item_qty), 0) FROM lots WHERE active AND status IN ('RECEIVED', 'STORED') AND (? = 0 OR warehouse_id = ?)", w, pool).await?,
        lots: count("SELECT COUNT(*) FROM lots WHERE active AND status IN ('RECEIVED', 'STORED') AND (? = 0 OR warehouse_id = ?)", w, pool).await?,
        near_expiry,
        expired: count(
            "SELECT COUNT(*) FROM lots WHERE active AND status IN ('RECEIVED', 'STORED') AND (? = 0 OR warehouse_id = ?)
               AND item_best_by_date IS NOT NULL AND datetime(item_best_by_date) <= datetime('now')",
            w,
            pool,
        )
        .await?,
        low_stock_items: count(
            "SELECT COUNT(DISTINCT ref_id) FROM exceptions WHERE status = 'NEW' AND active AND code = 5 AND (? = 0 OR warehouse_id = ?)",
            w,
            pool,
        )
        .await?,
        awaiting_putaway: count(
            "SELECT COUNT(DISTINCT pallet_id) FROM lots WHERE active AND status = 'RECEIVED' AND (? = 0 OR warehouse_id = ?)",
            w,
            pool,
        )
        .await?,
    };

    let workers = WorkerKpis {
        on_shift: count(
            "SELECT COUNT(DISTINCT sw.worker_id) FROM shift_workers sw JOIN shifts s ON s.id = sw.shift_id
             WHERE sw.active AND s.active AND datetime(s.start_time) <= datetime('now') AND datetime(s.end_time) > datetime('now')
               AND (? = 0 OR s.warehouse_id = ?)",
            w,
            pool,
        )
        .await?,
        clocked_in: count(
            "SELECT COUNT(DISTINCT t.user_id) FROM timeclock t
             LEFT JOIN workers wk ON wk.user_id = t.user_id
             WHERE t.clock_out IS NULL AND (? = 0 OR wk.default_warehouse_id = ?)",
            w,
            pool,
        )
        .await?,
        busy: count(
            "SELECT COUNT(DISTINCT t.user_id) FROM timeclock t
             LEFT JOIN workers wk ON wk.user_id = t.user_id
             WHERE t.clock_out IS NULL AND (? = 0 OR wk.default_warehouse_id = ?)
               AND (EXISTS (SELECT 1 FROM work_tasks k WHERE k.assigned_to = t.user_id AND k.active AND k.status = 'IN_PROGRESS')
                 OR EXISTS (SELECT 1 FROM indirect_activities i WHERE i.user_id = t.user_id AND i.active AND i.ended_at IS NULL))",
            w,
            pool,
        )
        .await?,
        idle: 0,
    };
    let workers = WorkerKpis { idle: workers.clocked_in - workers.busy, ..workers };
    let tasks = query_as(
        "SELECT kind, SUM(status IN ('OPEN', 'ASSIGNED')) AS waiting, SUM(status = 'IN_PROGRESS') AS in_progress,
            SUM(due_at IS NOT NULL AND due_at < datetime('now')) AS late,
            CAST((julianday('now') - julianday(MIN(CASE WHEN status IN ('OPEN', 'ASSIGNED') THEN created_at END))) * 1440 AS INTEGER) AS oldest_minutes
         FROM work_tasks WHERE active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND (? = 0 OR warehouse_id = ?)
         GROUP BY kind ORDER BY kind",
    )
    .bind(w)
    .bind(w)
    .fetch_all(pool)
    .await?;

    let cycle_counts = CycleCountKpis {
        pending: count("SELECT COUNT(*) FROM cycle_counts WHERE active AND status = 'PENDING' AND (? = 0 OR warehouse_id = ?)", w, pool).await?,
        due: query_scalar(
            "SELECT COUNT(*) FROM cycle_counts WHERE active AND status = 'PENDING' AND date(scheduled_for) <= ? AND (? = 0 OR warehouse_id = ?)",
        )
        .bind(today.to_string())
        .bind(w)
        .bind(w)
        .fetch_one(pool)
        .await?,
    };

    let returns = ReturnKpis {
        open_rmas: count("SELECT COUNT(*) FROM rmas WHERE status IN ('OPEN', 'PARTIALLY_RECEIVED') AND (? = 0 OR warehouse_id = ?)", w, pool).await?,
        awaiting_disposition: count(
            "SELECT COUNT(*) FROM inventory_holds h JOIN lots l ON l.id = h.scope_id
             WHERE h.status = 'ACTIVE' AND h.active AND h.scope_type = 'LOT' AND h.reason = 'RETURN_PENDING'
               AND l.active AND l.status IN ('RECEIVED', 'STORED') AND (? = 0 OR l.warehouse_id = ?)",
            w,
            pool,
        )
        .await?,
        recalls: count("SELECT COUNT(*) FROM recalls WHERE active AND status IN ('ACTIVE', 'RECOVERING') AND (? = 0 OR warehouse_id IN (0, ?))", w, pool).await?,
    };

    let upcoming_loads = query_as("SELECT l.id, l.load_type, l.status, l.reference_number, d.name AS dock_name, l.expected_delivery
        FROM loads l LEFT JOIN docks d ON d.id = l.dock_id
        WHERE l.active AND l.status NOT IN ('COMPLETED', 'CANCELLED') AND (? = 0 OR l.warehouse_id = ?)
        ORDER BY datetime(l.expected_delivery), l.id LIMIT 8")
        .bind(w)
        .bind(w)
        .fetch_all(pool)
        .await?;
    let recent_exceptions = query_as("SELECT id, warehouse_id, level, code, message, created_at FROM exceptions
        WHERE status = 'NEW' AND active AND (? = 0 OR warehouse_id = ?)
        ORDER BY level, datetime(created_at) DESC, id DESC LIMIT 6")
        .bind(w)
        .bind(w)
        .fetch_all(pool)
        .await?;

    Ok(Dashboard {
        warehouse_id,
        exceptions,
        inbound: load_kpis("RECEIVING", w, &day, pool).await?,
        outbound: load_kpis("SHIPPING", w, &day, pool).await?,
        docks: DockKpis {
            total: total_docks,
            occupied,
            utilization_pct: if total_docks > 0 { occupied * 100 / total_docks } else { 0 },
        },
        inventory,
        workers,
        cycle_counts,
        returns,
        tasks,
        upcoming_loads,
        recent_exceptions,
    })
}

/// The dashboard
#[utoipa::path(
    get,
    tag = "Dashboard",
    path = "/api/dashboard",
    params(("warehouseId" = Option<i64>, Query, description = "Warehouse, or 0 for all (default)")),
    responses((status = 200, body = Dashboard)),
)]
#[get("/dashboard")]
pub async fn get_dashboard(
    web::Query(query): web::Query<HashMap<String, String>>,
    _user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let warehouse_id = query_i64(&query, "warehouseId", 0)?;
    let dashboard = build_dashboard(warehouse_id, &app_state).await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(dashboard))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_dashboard);
}
