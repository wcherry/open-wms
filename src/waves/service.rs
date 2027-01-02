//! Waves (agent_docs/design.md §17.6): a planned group of orders released for picking together,
//! with a strategy for how the floor picks them:
//! - DISCRETE: a task per pick, as in §17.3;
//! - BATCH: the wave's tasks for the same lot (so SKU and location) on the same load are one
//!   group, picked as one total and sorted to orders at packing;
//! - CLUSTER: a picker takes up to `cluster_size` orders at once, one tote each, and each pick
//!   goes into its order's tote;
//! - ZONE: pickers claim only tasks in their zone (storage region); orders meet at packing.
//!
//! A wave selects orders that are planned onto open loads and not yet fully picked. Releasing
//! allocates those orders (only theirs) and their tasks join the wave.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::orders::service::OrderChange;
use crate::picking::Shortage;

pub mod wave_status {
    pub const PLANNED: &str = "PLANNED";
    pub const RELEASED: &str = "RELEASED";
    pub const PICKING: &str = "PICKING";
    pub const DONE: &str = "DONE";
    pub const CANCELLED: &str = "CANCELLED";
    pub const ALL: [&str; 5] = [PLANNED, RELEASED, PICKING, DONE, CANCELLED];
}

pub const STRATEGIES: [&str; 4] = ["DISCRETE", "BATCH", "CLUSTER", "ZONE"];

fn sql(s: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(s)
}

/// Moves released waves along with their tasks: PICKING once a task is started or finished,
/// DONE when none is left to do. Runs with every task sync.
pub async fn refresh_waves(conn: &mut SqliteConnection) -> Result<(), sqlx::Error> {
    query(
        "UPDATE waves SET status = 'PICKING', updated_at = CURRENT_TIMESTAMP WHERE status = 'RELEASED' AND active
           AND EXISTS (SELECT 1 FROM work_tasks t WHERE t.wave_id = waves.id AND t.active AND t.status IN ('IN_PROGRESS', 'DONE', 'SHORT'))",
    )
    .execute(&mut *conn)
    .await?;
    query(
        "UPDATE waves SET status = 'DONE', finished_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
         WHERE status IN ('RELEASED', 'PICKING') AND active
           AND NOT EXISTS (SELECT 1 FROM work_tasks t WHERE t.wave_id = waves.id AND t.active AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS'))",
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

// ------------------------------------------------------------------------------ rules and templates

/// Which orders a wave takes. Every rule left out matches everything.
#[derive(Debug, Clone, Default, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveRules {
    pub warehouse_id: i64,
    #[serde(default)]
    pub carrier_company_id: Option<i64>,
    #[serde(default)]
    pub ship_method: Option<String>,
    /// Orders due to ship on or before this day
    #[serde(default)]
    pub ship_by: Option<NaiveDate>,
    /// Orders of this priority or more urgent (1 is most urgent)
    #[serde(default)]
    pub max_priority: Option<i64>,
    #[serde(default)]
    pub max_orders: Option<i64>,
    /// Stop adding orders before the wave passes this many lines
    #[serde(default)]
    pub max_lines: Option<i64>,
    /// Only these orders (still checked to be pickable)
    #[serde(default)]
    pub order_ids: Option<Vec<i64>>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveTemplate {
    pub id: i64,
    pub warehouse_id: i64,
    pub name: String,
    pub strategy: String,
    pub carrier_company_id: Option<i64>,
    pub ship_method: Option<String>,
    pub ship_within_days: Option<i64>,
    pub max_priority: Option<i64>,
    pub max_orders: Option<i64>,
    pub max_lines: Option<i64>,
    /// HH:MM on the warehouse's clock (its `time_zone`)
    pub cutoff_time: Option<String>,
    pub cluster_size: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveTemplateDto {
    pub warehouse_id: i64,
    pub name: String,
    #[serde(default = "discrete")]
    pub strategy: String,
    #[serde(default)]
    pub carrier_company_id: Option<i64>,
    #[serde(default)]
    pub ship_method: Option<String>,
    #[serde(default)]
    pub ship_within_days: Option<i64>,
    #[serde(default)]
    pub max_priority: Option<i64>,
    #[serde(default)]
    pub max_orders: Option<i64>,
    #[serde(default)]
    pub max_lines: Option<i64>,
    #[serde(default)]
    pub cutoff_time: Option<String>,
    #[serde(default)]
    pub cluster_size: Option<i64>,
}

fn discrete() -> String {
    "DISCRETE".to_string()
}

fn check_strategy(s: &str) -> FlowResult<String> {
    let s = s.trim().to_uppercase();
    if STRATEGIES.contains(&s.as_str()) {
        Ok(s)
    } else {
        Err(FlowError::Invalid(format!("strategy must be one of {}: {s}", STRATEGIES.join(", "))))
    }
}

fn check_positive(name: &str, v: Option<i64>, max: i64) -> FlowResult<()> {
    match v {
        Some(v) if !(1..=max).contains(&v) => Err(FlowError::Invalid(format!("{name} must be 1 to {max}: {v}"))),
        _ => Ok(()),
    }
}

fn check_rules(r: &WaveRules) -> FlowResult<()> {
    check_positive("maxPriority", r.max_priority, 5)?;
    check_positive("maxOrders", r.max_orders, 10_000)?;
    check_positive("maxLines", r.max_lines, 100_000)?;
    if let Some(m) = r.ship_method.as_deref().filter(|m| !crate::orders::service::SHIP_METHODS.contains(&m.to_uppercase().as_str())) {
        return Err(FlowError::Invalid(format!("shipMethod must be one of {}: {m}", crate::orders::service::SHIP_METHODS.join(", "))));
    }
    Ok(())
}

/// The minutes past midnight of an HH:MM time.
fn time_of_day(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60 && m.to_string().len() <= 2).then_some(h * 60 + m)
}

const TEMPLATE_SELECT: &str = "SELECT id, warehouse_id, name, strategy, carrier_company_id, ship_method, ship_within_days, max_priority,
    max_orders, max_lines, cutoff_time, cluster_size FROM wave_templates WHERE active";

pub async fn find_templates(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<WaveTemplate>> {
    let rows = query_as(sql(format!("{TEMPLATE_SELECT} AND (? = 0 OR warehouse_id = ?) ORDER BY name")))
        .bind(warehouse_id)
        .bind(warehouse_id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows)
}

pub async fn find_template(conn: &mut SqliteConnection, id: i64) -> FlowResult<WaveTemplate> {
    let t: Option<WaveTemplate> = query_as(sql(format!("{TEMPLATE_SELECT} AND id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    t.ok_or_else(|| FlowError::NotFound(format!("Wave template {id}")))
}

pub async fn save_template(conn: &mut SqliteConnection, id: Option<i64>, dto: &WaveTemplateDto, user_id: i64) -> FlowResult<WaveTemplate> {
    let name = dto.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(FlowError::Invalid("A wave template needs a name of up to 64 characters".to_string()));
    }
    let strategy = check_strategy(&dto.strategy)?;
    let rules = WaveRules {
        warehouse_id: dto.warehouse_id,
        ship_method: dto.ship_method.clone(),
        max_priority: dto.max_priority,
        max_orders: dto.max_orders,
        max_lines: dto.max_lines,
        ..Default::default()
    };
    check_rules(&rules)?;
    check_positive("clusterSize", dto.cluster_size, 20)?;
    if dto.ship_within_days.is_some_and(|d| !(0..=60).contains(&d)) {
        return Err(FlowError::Invalid("shipWithinDays must be 0 to 60".to_string()));
    }
    let cutoff = dto.cutoff_time.as_deref().map(str::trim).filter(|c| !c.is_empty());
    if let Some(c) = cutoff.filter(|c| time_of_day(c).is_none()) {
        return Err(FlowError::Invalid(format!("cutoffTime must be HH:MM: {c}")));
    }
    let taken: Option<i64> = query_scalar("SELECT id FROM wave_templates WHERE active AND warehouse_id = ? AND name = ? AND id <> ?")
        .bind(dto.warehouse_id)
        .bind(name)
        .bind(id.unwrap_or(0))
        .fetch_optional(&mut *conn)
        .await?;
    if let Some(other) = taken {
        return Err(FlowError::Conflict(format!("Wave template {name} already exists (id {other})")));
    }
    let ship_method = dto.ship_method.as_deref().map(str::to_uppercase);
    let id = match id {
        Some(id) => {
            find_template(conn, id).await?;
            query("UPDATE wave_templates SET warehouse_id = ?, name = ?, strategy = ?, carrier_company_id = ?, ship_method = ?, ship_within_days = ?,
                    max_priority = ?, max_orders = ?, max_lines = ?, cutoff_time = ?, cluster_size = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
                 WHERE id = ?")
                .bind(dto.warehouse_id)
                .bind(name)
                .bind(&strategy)
                .bind(dto.carrier_company_id)
                .bind(&ship_method)
                .bind(dto.ship_within_days)
                .bind(dto.max_priority)
                .bind(dto.max_orders)
                .bind(dto.max_lines)
                .bind(cutoff)
                .bind(dto.cluster_size)
                .bind(user_id)
                .bind(id)
                .execute(&mut *conn)
                .await?;
            id
        }
        None => sqlx::query_scalar::<_, i64>(
            "INSERT INTO wave_templates (warehouse_id, name, strategy, carrier_company_id, ship_method, ship_within_days, max_priority, max_orders,
                max_lines, cutoff_time, cluster_size, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(dto.warehouse_id)
        .bind(name)
        .bind(&strategy)
        .bind(dto.carrier_company_id)
        .bind(&ship_method)
        .bind(dto.ship_within_days)
        .bind(dto.max_priority)
        .bind(dto.max_orders)
        .bind(dto.max_lines)
        .bind(cutoff)
        .bind(dto.cluster_size)
        .bind(user_id)
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?
        ,
    };
    find_template(conn, id).await
}

pub async fn delete_template(conn: &mut SqliteConnection, id: i64, user_id: i64) -> FlowResult<()> {
    let done = query("UPDATE wave_templates SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND active")
        .bind(user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    if done.rows_affected() == 0 {
        return Err(FlowError::NotFound(format!("Wave template {id}")));
    }
    Ok(())
}

/// A template's rules for a wave on `day` (the warehouse's date), and its cutoff that day: the
/// template's HH:MM on the warehouse's clock, as UTC (KI-74).
fn template_rules(t: &WaveTemplate, day: NaiveDate, tz: chrono_tz::Tz) -> (WaveRules, Option<DateTime<Utc>>) {
    let rules = WaveRules {
        warehouse_id: t.warehouse_id,
        carrier_company_id: t.carrier_company_id,
        ship_method: t.ship_method.clone(),
        ship_by: t.ship_within_days.map(|d| day + chrono::Duration::days(d)),
        max_priority: t.max_priority,
        max_orders: t.max_orders,
        max_lines: t.max_lines,
        order_ids: None,
    };
    let cutoff = t.cutoff_time.as_deref().and_then(time_of_day).and_then(|m| day.and_hms_opt(m / 60, m % 60, 0)).map(|d| crate::common::local_to_utc(tz, d));
    (rules, cutoff)
}

// ------------------------------------------------------------------------------ choosing orders

/// An order a wave would take, with what is left to pick of it on open loads.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveOrder {
    pub order_id: i64,
    pub order_number: String,
    pub customer_name: Option<String>,
    pub priority: i64,
    pub requested_ship_date: Option<DateTime<Utc>>,
    pub ship_method: Option<String>,
    pub carrier_name: Option<String>,
    pub status: String,
    /// Load lines with something left to pick
    pub lines: i64,
    /// Base units left to pick
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WavePreview {
    pub orders: Vec<WaveOrder>,
    pub lines: i64,
    pub qty: i64,
    /// At least one task per line; more where a line takes several lots
    pub estimated_tasks: i64,
}

/// What is left to pick of each order on loads that aren't shipped or cancelled.
const OPEN_WORK: &str = "SELECT ol.order_id, COUNT(*) AS lines, SUM(ll.qty - COALESCE((SELECT SUM(p.qty) FROM picks p
        WHERE p.load_line_id = ll.id AND p.status = 'PICKED' AND p.active), 0)) AS qty
    FROM load_lines ll JOIN loads ld ON ld.id = ll.load_id JOIN order_lines ol ON ol.id = ll.order_line_id
    WHERE ll.active AND ld.active AND ld.status NOT IN ('COMPLETED', 'CANCELLED') AND ol.active
      AND ll.qty > COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.load_line_id = ll.id AND p.status = 'PICKED' AND p.active), 0)
    GROUP BY ol.order_id";

/// The orders the rules select, most urgent first: in the warehouse, not on hold, cancelled or
/// shipped, with something planned and left to pick, and in no other open wave.
pub async fn preview(conn: &mut SqliteConnection, rules: &WaveRules) -> FlowResult<WavePreview> {
    check_rules(rules)?;
    let mut wheres = String::new();
    if let Some(c) = rules.carrier_company_id {
        wheres.push_str(&format!(" AND o.carrier_company_id = {c}"));
    }
    if let Some(p) = rules.max_priority {
        wheres.push_str(&format!(" AND o.priority <= {p}"));
    }
    if let Some(ids) = rules.order_ids.as_ref().filter(|ids| !ids.is_empty()) {
        wheres.push_str(&format!(" AND o.id IN ({})", ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")));
    }
    let candidates: Vec<WaveOrder> = query_as(sql(format!(
        "SELECT o.id AS order_id, o.order_number, cu.name AS customer_name, o.priority, o.requested_ship_date, o.ship_method,
            ca.name AS carrier_name, o.status, w.lines, w.qty
         FROM orders o JOIN ({OPEN_WORK}) w ON w.order_id = o.id
         LEFT JOIN companies cu ON cu.id = o.customer_company_id LEFT JOIN companies ca ON ca.id = o.carrier_company_id
         WHERE o.active AND o.warehouse_id = ? AND o.status NOT IN ('ON_HOLD', 'CANCELLED', 'SHIPPED')
           AND (? IS NULL OR o.ship_method = ?)
           AND (? IS NULL OR date(o.requested_ship_date) <= date(?))
           AND NOT EXISTS (SELECT 1 FROM wave_orders wo JOIN waves wv ON wv.id = wo.wave_id
               WHERE wo.order_id = o.id AND wv.active AND wv.status IN ('PLANNED', 'RELEASED', 'PICKING'))
           {wheres}
         ORDER BY o.priority, o.requested_ship_date IS NULL, datetime(o.requested_ship_date), o.id"
    )))
    .bind(rules.warehouse_id)
    .bind(rules.ship_method.as_deref().map(str::to_uppercase))
    .bind(rules.ship_method.as_deref().map(str::to_uppercase))
    .bind(rules.ship_by)
    .bind(rules.ship_by)
    .fetch_all(&mut *conn)
    .await?;

    let mut orders = Vec::new();
    let mut lines = 0;
    for o in candidates {
        if rules.max_orders.is_some_and(|m| orders.len() as i64 >= m) || rules.max_lines.is_some_and(|m| lines + o.lines > m) {
            break;
        }
        lines += o.lines;
        orders.push(o);
    }
    let qty = orders.iter().map(|o| o.qty).sum();
    Ok(WavePreview { lines, qty, estimated_tasks: lines, orders })
}

// ------------------------------------------------------------------------------ waves

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveDto {
    /// Default: the template's name and the time
    #[serde(default)]
    pub name: Option<String>,
    /// Default: the template's, else DISCRETE
    #[serde(default)]
    pub strategy: Option<String>,
    #[serde(default)]
    pub template_id: Option<i64>,
    /// Required without a template
    #[serde(default)]
    pub rules: Option<WaveRules>,
    /// When the wave must be picked by (WAVE_AT_RISK before it); default: the template's cutoff today
    #[serde(default)]
    pub cutoff_at: Option<DateTime<Utc>>,
    /// Totes per picker for CLUSTER; default the template's, else 4
    #[serde(default)]
    pub cluster_size: Option<i64>,
}

/// The rules and settings a wave request comes to, with a template's filling the gaps.
pub async fn resolve(conn: &mut SqliteConnection, dto: &WaveDto) -> FlowResult<(WaveRules, String, Option<DateTime<Utc>>, i64, String)> {
    let template = match dto.template_id {
        Some(id) => Some(find_template(conn, id).await?),
        None => None,
    };
    let (rules, cutoff) = match (&dto.rules, &template) {
        (Some(r), _) => (r.clone(), None),
        (None, Some(t)) => {
            let zone: Option<String> = query_scalar("SELECT value FROM settings WHERE name = 'time_zone' AND warehouse_id IN (?, 0) ORDER BY warehouse_id DESC LIMIT 1")
                .bind(t.warehouse_id)
                .fetch_optional(&mut *conn)
                .await?;
            let tz = zone.as_deref().and_then(crate::common::parse_time_zone).unwrap_or(chrono_tz::UTC);
            template_rules(t, Utc::now().with_timezone(&tz).date_naive(), tz)
        }
        (None, None) => return Err(FlowError::Invalid("Give rules or a templateId".to_string())),
    };
    let strategy = check_strategy(dto.strategy.as_deref().or(template.as_ref().map(|t| t.strategy.as_str())).unwrap_or("DISCRETE"))?;
    let cluster = dto.cluster_size.or(template.as_ref().and_then(|t| t.cluster_size)).unwrap_or(4);
    check_positive("clusterSize", Some(cluster), 20)?;
    let name = dto.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| {
        format!("{} {}", template.as_ref().map(|t| t.name.as_str()).unwrap_or("Wave"), Utc::now().format("%Y-%m-%d %H:%M"))
    });
    if name.chars().count() > 64 {
        return Err(FlowError::Invalid("A wave name is up to 64 characters".to_string()));
    }
    Ok((rules, strategy, dto.cutoff_at.or(cutoff), cluster, name))
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Wave {
    pub id: i64,
    pub warehouse_id: i64,
    pub name: String,
    /// PLANNED, RELEASED, PICKING, DONE or CANCELLED
    pub status: String,
    pub strategy: String,
    pub template_id: Option<i64>,
    pub cutoff_at: Option<DateTime<Utc>>,
    pub cluster_size: i64,
    pub released_at: Option<DateTime<Utc>>,
    pub released_by_name: Option<String>,
    pub finished_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
    pub orders: i64,
    pub tasks_total: i64,
    pub tasks_done: i64,
    pub tasks_short: i64,
    /// Open, assigned or in progress
    pub tasks_left: i64,
}

const WAVE_SELECT: &str = "SELECT w.id, w.warehouse_id, w.name, w.status, w.strategy, w.template_id, w.cutoff_at, w.cluster_size, w.released_at,
        CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS released_by_name, w.finished_at, w.created_at,
        (SELECT COUNT(*) FROM wave_orders wo WHERE wo.wave_id = w.id) AS orders,
        (SELECT COUNT(*) FROM work_tasks t WHERE t.wave_id = w.id AND t.active AND t.status <> 'CANCELLED') AS tasks_total,
        (SELECT COUNT(*) FROM work_tasks t WHERE t.wave_id = w.id AND t.active AND t.status = 'DONE') AS tasks_done,
        (SELECT COUNT(*) FROM work_tasks t WHERE t.wave_id = w.id AND t.active AND t.status = 'SHORT') AS tasks_short,
        (SELECT COUNT(*) FROM work_tasks t WHERE t.wave_id = w.id AND t.active AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')) AS tasks_left
    FROM waves w LEFT JOIN users u ON u.id = w.released_by WHERE w.active";

pub async fn find_waves(conn: &mut SqliteConnection, warehouse_id: i64, statuses: &[String]) -> FlowResult<Vec<Wave>> {
    let mut wheres = String::new();
    if warehouse_id > 0 {
        wheres.push_str(&format!(" AND w.warehouse_id = {warehouse_id}"));
    }
    if !statuses.is_empty() {
        // Checked against wave_status::ALL by the handler.
        wheres.push_str(&format!(" AND w.status IN ({})", statuses.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(", ")));
    }
    let waves = query_as(sql(format!("{WAVE_SELECT}{wheres} ORDER BY w.status IN ('DONE', 'CANCELLED'), w.cutoff_at IS NULL, w.cutoff_at, w.id DESC LIMIT 200")))
        .fetch_all(&mut *conn)
        .await?;
    Ok(waves)
}

pub async fn find_wave(conn: &mut SqliteConnection, id: i64) -> FlowResult<Wave> {
    let w: Option<Wave> = query_as(sql(format!("{WAVE_SELECT} AND w.id = ?"))).bind(id).fetch_optional(&mut *conn).await?;
    w.ok_or_else(|| FlowError::NotFound(format!("Wave {id}")))
}

/// Task counts of a wave for one zone or one picker.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveProgress {
    /// The storage region, or the picker's name; null: no region, or not assigned
    pub key: Option<String>,
    pub total: i64,
    pub done: i64,
    pub short: i64,
    pub left: i64,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveOrderProgress {
    pub order_id: i64,
    pub order_number: String,
    pub status: String,
    pub tote_scan_code: Option<String>,
    pub tasks_total: i64,
    pub tasks_left: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WaveDetail {
    pub wave: Wave,
    pub orders: Vec<WaveOrderProgress>,
    pub by_zone: Vec<WaveProgress>,
    pub by_picker: Vec<WaveProgress>,
}

const COUNTS: &str = "COUNT(*) AS total, SUM(t.status = 'DONE') AS done, SUM(t.status = 'SHORT') AS short,
    SUM(t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')) AS left";

pub async fn find_detail(conn: &mut SqliteConnection, id: i64) -> FlowResult<WaveDetail> {
    let wave = find_wave(conn, id).await?;
    let orders = query_as(
        "SELECT o.id AS order_id, o.order_number, o.status,
            (SELECT MAX(t.tote_scan_code) FROM work_tasks t WHERE t.wave_id = wo.wave_id AND t.order_id = o.id AND t.active) AS tote_scan_code,
            (SELECT COUNT(*) FROM work_tasks t WHERE t.wave_id = wo.wave_id AND t.order_id = o.id AND t.active AND t.status <> 'CANCELLED') AS tasks_total,
            (SELECT COUNT(*) FROM work_tasks t WHERE t.wave_id = wo.wave_id AND t.order_id = o.id AND t.active AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')) AS tasks_left
         FROM wave_orders wo JOIN orders o ON o.id = wo.order_id WHERE wo.wave_id = ? ORDER BY o.priority, o.id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    let by_zone = query_as(sql(format!(
        "SELECT ss.storage_region AS key, {COUNTS} FROM work_tasks t LEFT JOIN storage_space ss ON ss.id = t.from_storage_id
         WHERE t.wave_id = ? AND t.active AND t.status <> 'CANCELLED' GROUP BY ss.storage_region ORDER BY ss.storage_region"
    )))
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    let by_picker = query_as(sql(format!(
        "SELECT CASE WHEN u.id IS NULL THEN NULL ELSE u.first_name || ' ' || u.last_name END AS key, {COUNTS}
         FROM work_tasks t LEFT JOIN users u ON u.id = t.assigned_to
         WHERE t.wave_id = ? AND t.active AND t.status <> 'CANCELLED' GROUP BY t.assigned_to ORDER BY key"
    )))
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(WaveDetail { wave, orders, by_zone, by_picker })
}

/// Creates a PLANNED wave of the orders the rules select now. 400 when none is selected.
pub async fn create_wave(conn: &mut SqliteConnection, dto: &WaveDto, user_id: i64) -> FlowResult<WaveDetail> {
    let (rules, strategy, cutoff, cluster, name) = resolve(conn, dto).await?;
    let chosen = preview(conn, &rules).await?;
    if chosen.orders.is_empty() {
        return Err(FlowError::Invalid("No orders match: a wave takes orders planned onto open loads with something left to pick".to_string()));
    }
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO waves (warehouse_id, name, status, strategy, template_id, cutoff_at, cluster_size, created_by, updated_by)
         VALUES (?, ?, 'PLANNED', ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(rules.warehouse_id)
    .bind(&name)
    .bind(&strategy)
    .bind(dto.template_id)
    .bind(cutoff)
    .bind(cluster)
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *conn)
    .await?
    ;
    for o in &chosen.orders {
        query("INSERT INTO wave_orders (wave_id, order_id) VALUES (?, ?)").bind(id).bind(o.order_id).execute(&mut *conn).await?;
    }
    find_detail(conn, id).await
}

async fn wave_order_ids(conn: &mut SqliteConnection, id: i64) -> FlowResult<Vec<i64>> {
    Ok(query_scalar("SELECT order_id FROM wave_orders WHERE wave_id = ? ORDER BY order_id").bind(id).fetch_all(&mut *conn).await?)
}

/// The open shipping loads holding the wave's orders.
async fn wave_loads(conn: &mut SqliteConnection, id: i64) -> FlowResult<Vec<i64>> {
    Ok(query_scalar(
        "SELECT DISTINCT ll.load_id FROM load_lines ll JOIN order_lines ol ON ol.id = ll.order_line_id JOIN wave_orders wo ON wo.order_id = ol.order_id
         JOIN loads ld ON ld.id = ll.load_id WHERE wo.wave_id = ? AND ll.active AND ld.active AND ld.status NOT IN ('COMPLETED', 'CANCELLED')
         ORDER BY ll.load_id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?)
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReleasedWave {
    pub wave: WaveDetail,
    /// What couldn't be allocated
    pub shortages: Vec<Shortage>,
}

/// Releases a PLANNED wave: allocates its orders on their loads (only theirs), puts their pick
/// tasks in the wave and, for BATCH, groups tasks of the same lot on the same load. 409 unless
/// PLANNED. Returns the order changes to emit.
pub async fn release_wave(conn: &mut SqliteConnection, id: i64, user: &AuthenticatedUser) -> FlowResult<(ReleasedWave, Vec<OrderChange>)> {
    let wave = find_wave(conn, id).await?;
    if wave.status != wave_status::PLANNED {
        return Err(FlowError::Conflict(format!("Wave {} is {}; only a planned wave can be released", wave.name, wave.status.to_lowercase())));
    }
    query("UPDATE waves SET status = 'RELEASED', released_at = CURRENT_TIMESTAMP, released_by = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    let orders = wave_order_ids(conn, id).await?;
    let mut shortages = Vec::new();
    for load in wave_loads(conn, id).await? {
        let allocation = crate::picking::allocate_in(conn, load, false, &[], Some(&orders), user).await?;
        shortages.extend(allocation.shortages);
    }
    // Tasks allocated before the wave join it, unless someone already has them.
    let ids = orders.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    query(sql(format!(
        "UPDATE work_tasks SET wave_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE kind = 'PICK' AND active AND status = 'OPEN' AND wave_id IS NULL AND order_id IN ({ids})"
    )))
    .bind(id)
    .bind(user.user_id)
    .execute(&mut *conn)
    .await?;
    if wave.strategy == "BATCH" {
        query(
            "UPDATE work_tasks SET group_id = (SELECT MIN(t2.id) FROM work_tasks t2 WHERE t2.wave_id = work_tasks.wave_id AND t2.load_id = work_tasks.load_id
                    AND t2.lot_id = work_tasks.lot_id AND t2.status = 'OPEN' AND t2.active), updated_by = ?, updated_at = CURRENT_TIMESTAMP
             WHERE wave_id = ? AND status = 'OPEN' AND active
               AND (SELECT COUNT(*) FROM work_tasks t2 WHERE t2.wave_id = work_tasks.wave_id AND t2.load_id = work_tasks.load_id
                    AND t2.lot_id = work_tasks.lot_id AND t2.status = 'OPEN' AND t2.active) > 1",
        )
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    }
    refresh_waves(conn).await?;
    let mut changes = Vec::new();
    for load in wave_loads(conn, id).await? {
        changes.extend(crate::orders::service::refresh_load_orders(conn, load, user.user_id).await?);
    }
    Ok((ReleasedWave { wave: find_detail(conn, id).await?, shortages }, changes))
}

/// Cancels a wave. Once released, its pending picks are cancelled (so their stock is free
/// again) and its orders go back to being planned. 409 for a DONE or CANCELLED wave.
pub async fn cancel_wave(conn: &mut SqliteConnection, id: i64, user: &AuthenticatedUser) -> FlowResult<(WaveDetail, Vec<OrderChange>)> {
    let wave = find_wave(conn, id).await?;
    if wave.status == wave_status::DONE || wave.status == wave_status::CANCELLED {
        return Err(FlowError::Conflict(format!("Wave {} is {}", wave.name, wave.status.to_lowercase())));
    }
    let loads = wave_loads(conn, id).await?;
    query(
        "UPDATE picks SET status = 'CANCELLED', updated_by = ?, updated_at = CURRENT_TIMESTAMP
         WHERE status = 'PENDING' AND id IN (SELECT pick_id FROM work_tasks WHERE wave_id = ? AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS'))",
    )
    .bind(user.user_id)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    query("UPDATE waves SET status = 'CANCELLED', finished_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(user.user_id)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    crate::tasks::service::sync_pick_tasks(conn, user.user_id).await?;
    let mut changes = Vec::new();
    for load in loads {
        changes.extend(crate::orders::service::refresh_load_orders(conn, load, user.user_id).await?);
    }
    Ok((find_detail(conn, id).await?, changes))
}

// ------------------------------------------------------------------------------ cluster picking

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StartClusterDto {
    pub warehouse_id: i64,
    /// The empty totes on the cart, in order; one order goes into each
    pub totes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClusterTote {
    pub tote_scan_code: String,
    pub order_id: i64,
    pub order_number: String,
    pub tasks: i64,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Cluster {
    pub wave_id: Option<i64>,
    pub wave_name: Option<String>,
    /// Empty when no cluster wave has orders waiting
    pub totes: Vec<ClusterTote>,
}

/// Gives the picker up to `cluster_size` orders of the most urgent released CLUSTER wave, one
/// per tote: their tasks become the picker's, each with its tote. A tote already in use is a
/// 409.
pub async fn start_cluster(conn: &mut SqliteConnection, dto: &StartClusterDto, user_id: i64) -> FlowResult<Cluster> {
    let totes: Vec<String> = dto.totes.iter().map(|t| crate::labels::service::lpn_from_scan(t)).filter(|t| !t.is_empty()).collect();
    if totes.is_empty() {
        return Err(FlowError::Invalid("Scan the totes on your cart".to_string()));
    }
    let mut seen = HashMap::new();
    for t in &totes {
        if seen.insert(t.to_uppercase(), ()).is_some() {
            return Err(FlowError::Invalid(format!("Tote {t} is scanned twice")));
        }
        let in_use: Option<String> = query_scalar(
            "SELECT o.order_number FROM work_tasks wt JOIN orders o ON o.id = wt.order_id
             WHERE UPPER(wt.tote_scan_code) = UPPER(?) AND wt.active AND wt.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') LIMIT 1",
        )
        .bind(t)
        .fetch_optional(&mut *conn)
        .await?;
        if let Some(order) = in_use {
            return Err(FlowError::Conflict(format!("Tote {t} already holds order {order}")));
        }
        // Anything left in it would be packed with the order (KI-75).
        if let Some(what) = crate::picking::held_in(&mut *conn, t).await? {
            return Err(FlowError::Conflict(format!("Tote {t} isn't empty: it holds {what}. Empty it or take another")));
        }
    }
    let wave: Option<(i64, String, i64)> = query_as(
        "SELECT w.id, w.name, w.cluster_size FROM waves w
         WHERE w.warehouse_id = ? AND w.active AND w.strategy = 'CLUSTER' AND w.status IN ('RELEASED', 'PICKING')
           AND EXISTS (SELECT 1 FROM work_tasks t WHERE t.wave_id = w.id AND t.active AND t.status = 'OPEN' AND t.tote_scan_code IS NULL AND NOT t.held)
         ORDER BY w.cutoff_at IS NULL, w.cutoff_at, w.id LIMIT 1",
    )
    .bind(dto.warehouse_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((wave_id, wave_name, size)) = wave else {
        return Ok(Cluster { wave_id: None, wave_name: None, totes: vec![] });
    };
    let orders: Vec<(i64, String)> = query_as(
        "SELECT o.id, o.order_number FROM orders o WHERE o.id IN (
            SELECT t.order_id FROM work_tasks t WHERE t.wave_id = ? AND t.active AND t.status = 'OPEN' AND t.tote_scan_code IS NULL AND NOT t.held)
         ORDER BY o.priority, o.requested_ship_date, o.id",
    )
    .bind(wave_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = Vec::new();
    let mut free = totes.into_iter().take(size.max(1) as usize);
    for (order_id, order_number) in orders {
        let Some(tote) = free.next() else { break };
        // Only OPEN tasks are taken, so a picker starting a cluster at the same time can't get them too.
        let taken = query(
            "UPDATE work_tasks SET tote_scan_code = ?, assigned_to = ?, status = 'ASSIGNED', claimed_at = CURRENT_TIMESTAMP, updated_by = ?, updated_at = CURRENT_TIMESTAMP
             WHERE wave_id = ? AND order_id = ? AND active AND status = 'OPEN' AND tote_scan_code IS NULL AND NOT held",
        )
        .bind(&tote)
        .bind(user_id)
        .bind(user_id)
        .bind(wave_id)
        .bind(order_id)
        .execute(&mut *conn)
        .await?;
        query("INSERT INTO work_task_events (task_id, event, user_id, detail)
            SELECT id, 'CLAIMED', ?, 'Cluster tote ' || ? FROM work_tasks WHERE wave_id = ? AND order_id = ? AND tote_scan_code = ? AND status = 'ASSIGNED' AND active")
            .bind(user_id)
            .bind(&tote)
            .bind(wave_id)
            .bind(order_id)
            .bind(&tote)
            .execute(&mut *conn)
            .await?;
        if taken.rows_affected() > 0 {
            out.push(ClusterTote { tote_scan_code: tote, order_id, order_number, tasks: taken.rows_affected() as i64 });
        }
    }
    Ok(Cluster { wave_id: Some(wave_id), wave_name: Some(wave_name), totes: out })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_give_rules_for_a_day() {
        assert_eq!(time_of_day("14:30"), Some(870));
        assert_eq!(time_of_day("24:00"), None);
        assert_eq!(time_of_day("9:5"), Some(545));
        let t = WaveTemplate {
            id: 1,
            warehouse_id: 1,
            name: "PM".into(),
            strategy: "ZONE".into(),
            carrier_company_id: Some(4),
            ship_method: Some("LTL".into()),
            ship_within_days: Some(1),
            max_priority: None,
            max_orders: Some(20),
            max_lines: None,
            cutoff_time: Some("15:00".into()),
            cluster_size: None,
        };
        let day = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();
        let (rules, cutoff) = template_rules(&t, day, chrono_tz::UTC);
        assert_eq!((rules.ship_by, rules.carrier_company_id, rules.max_orders), (NaiveDate::from_ymd_opt(2026, 12, 14), Some(4), Some(20)));
        assert_eq!(cutoff.unwrap().to_rfc3339(), "2026-12-13T15:00:00+00:00");
        // 15:00 in Fresno is 23:00 UTC in December (KI-74)
        let (_, cutoff) = template_rules(&t, day, chrono_tz::America::Los_Angeles);
        assert_eq!(cutoff.unwrap().to_rfc3339(), "2026-12-13T23:00:00+00:00");
    }
}
