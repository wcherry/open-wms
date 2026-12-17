//! Live overlays on the layout (agent_docs/design.md §25.7): one number per location from the
//! tables that hold it, and the same rolled up per layout object, so the plan can shade a whole
//! rack run while its panel lists the locations.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::{query_as, SqlitePool};
use utoipa::{IntoParams, ToSchema};

use super::model::{Kind, Props};
use crate::common::{AppState, FlowError, FlowResult};

pub const KINDS: [&str; 8] = ["OCCUPANCY", "EXPIRY", "ACTIVITY", "TASKS", "HOLDS", "TEMPERATURE", "VALUE", "REPLENISHMENT"];

/// Lots on hand at a location.
const IN_STOCK: &str = "l.active AND l.status NOT IN ('SHIPPED', 'EXPIRED', 'REMOVED')";

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OverlayQuery {
    /// OCCUPANCY, EXPIRY, ACTIVITY, TASKS, HOLDS, TEMPERATURE, VALUE (VIEW_FINANCIALS) or REPLENISHMENT
    pub kind: String,
    /// For ACTIVITY: 24h (default) or 7d
    pub period: Option<String>,
}

/// How a value reads: NONE (nothing to flag), OK, WARN or ALERT.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum Level {
    None,
    Ok,
    Warn,
    Alert,
}

/// Where a generated location sits in its object.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct SlotRef {
    pub bay: i64,
    pub level: i64,
    pub position: i64,
}

/// One location's value.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocationOverlay {
    pub storage_id: i64,
    pub name: String,
    /// The layout object it belongs to: the one that generated it, or the SPACE object it is placed as
    pub object_key: Option<String>,
    /// Its slot in the object (generated locations only), to find it in the 3D view
    pub slot: Option<SlotRef>,
    pub value: f64,
    /// The value in words, e.g. "3 of 4 pallets", "expires in 5 days"
    pub label: String,
    pub level: Level,
}

/// A layout object's locations rolled up: a ratio for occupancy and replenishment, the lowest
/// for expiry, otherwise the sum.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ObjectOverlay {
    pub object_key: String,
    pub value: f64,
    pub label: String,
    /// The worst level among its locations (for OCCUPANCY, from the object's overall percentage)
    pub level: Level,
    /// How many of its locations have a value
    pub locations: i64,
}

/// One overlay for a warehouse.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Overlay {
    pub kind: String,
    pub period: Option<String>,
    /// What `value` counts: "%", "days", "picks", "items", "lots" or "currency"
    pub unit: String,
    /// Locations with something to show (every location with a capacity, for OCCUPANCY)
    pub locations: Vec<LocationOverlay>,
    pub objects: Vec<ObjectOverlay>,
    /// The largest location value, to scale a heat map
    pub max: f64,
    pub generated_at: String,
}

/// A location's raw numbers: `num` and `den` for ratios (den 0 = a plain value in `num`).
struct Raw {
    num: f64,
    den: f64,
    label: String,
    level: Level,
}

enum Rollup {
    Ratio,
    Min,
    Sum,
}

#[derive(sqlx::FromRow)]
struct Loc {
    id: i64,
    name: String,
    layout_object_key: Option<String>,
    bay: Option<i64>,
    level: Option<i64>,
    position: Option<i64>,
}

fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The caller checks VIEW_FINANCIALS for VALUE.
pub async fn overlay(warehouse_id: i64, q: &OverlayQuery, app: &AppState) -> FlowResult<Overlay> {
    let pool = &app.pool;
    super::service::require_warehouse(warehouse_id, pool).await?;
    let kind = q.kind.trim().to_uppercase();
    if !KINDS.contains(&kind.as_str()) {
        return Err(FlowError::Invalid(format!("Unknown overlay {kind}: use one of {}", KINDS.join(", "))));
    }
    let period = match (kind.as_str(), q.period.as_deref().map(str::trim)) {
        ("ACTIVITY", None | Some("") | Some("24h")) => Some("24h".to_string()),
        ("ACTIVITY", Some("7d")) => Some("7d".to_string()),
        ("ACTIVITY", Some(other)) => return Err(FlowError::Invalid(format!("Unknown period {other}: use 24h or 7d"))),
        _ => None,
    };

    let (unit, rollup, raw) = match kind.as_str() {
        "OCCUPANCY" => ("%", Rollup::Ratio, occupancy(warehouse_id, pool).await?),
        "EXPIRY" => {
            let warn = app.get_setting_as_i64_or_default(warehouse_id, "best_by_date_warning_days", 7);
            ("days", Rollup::Min, expiry(warehouse_id, warn, pool).await?)
        }
        "ACTIVITY" => ("picks", Rollup::Sum, activity(warehouse_id, period.as_deref() == Some("7d"), pool).await?),
        "TASKS" => ("items", Rollup::Sum, tasks(warehouse_id, pool).await?),
        "HOLDS" => ("lots", Rollup::Sum, holds(warehouse_id, pool).await?),
        "TEMPERATURE" => ("lots", Rollup::Sum, temperature(warehouse_id, pool).await?),
        "VALUE" => ("currency", Rollup::Sum, value(warehouse_id, pool).await?),
        _ => ("%", Rollup::Ratio, replenishment(warehouse_id, pool).await?),
    };

    let locs: Vec<Loc> = query_as("SELECT id, name, layout_object_key, bay, level, position FROM storage_space WHERE warehouse_id = ? AND active")
        .bind(warehouse_id)
        .fetch_all(pool)
        .await?;
    let placed = placed_spaces(warehouse_id, pool).await?;

    let mut locations = Vec::new();
    let mut by_object: HashMap<String, (f64, f64, f64, Level, i64)> = HashMap::new();
    for loc in locs {
        let Some(r) = raw.get(&loc.id) else { continue };
        let object_key = loc.layout_object_key.clone().or_else(|| placed.get(&loc.id).cloned());
        let value = if r.den > 0.0 { r.num / r.den * 100.0 } else { r.num };
        if let Some(key) = &object_key {
            let e = by_object.entry(key.clone()).or_insert((0.0, 0.0, f64::INFINITY, Level::None, 0));
            e.0 += r.num;
            e.1 += r.den;
            e.2 = e.2.min(value);
            e.3 = e.3.max(r.level);
            e.4 += 1;
        }
        let slot = match (loc.bay, loc.level, loc.position) {
            (Some(bay), Some(level), Some(position)) => Some(SlotRef { bay, level, position }),
            _ => None,
        };
        locations.push(LocationOverlay { storage_id: loc.id, name: loc.name, object_key, slot, value: round(value), label: r.label.clone(), level: r.level });
    }
    let mut objects: Vec<ObjectOverlay> = by_object
        .into_iter()
        .map(|(object_key, (num, den, min, level, count))| {
            let (value, label) = match rollup {
                Rollup::Ratio if kind == "OCCUPANCY" => (if den > 0.0 { num / den * 100.0 } else { 0.0 }, format!("{} of {} pallet places used", num as i64, den as i64)),
                Rollup::Ratio => (min, format!("Lowest face at {}% of its max", round(min))),
                Rollup::Min => (min, expiry_label(min as i64)),
                Rollup::Sum => (num, sum_label(&kind, num, count)),
            };
            // Occupancy colours an object by how full it is overall: one full position in a
            // mostly empty rack isn't a full rack. The others show their worst location.
            let level = if kind == "OCCUPANCY" { occupancy_level(value) } else { level };
            ObjectOverlay { object_key, value: round(value), label, level, locations: count }
        })
        .collect();
    objects.sort_by(|a, b| a.object_key.cmp(&b.object_key));
    locations.sort_by_key(|l| l.storage_id);
    let max = locations.iter().map(|l| l.value).fold(0.0, f64::max);
    Ok(Overlay { kind, period, unit: unit.to_string(), locations, objects, max, generated_at: chrono::Utc::now().to_rfc3339() })
}

fn occupancy_level(percent: f64) -> Level {
    if percent >= 100.0 {
        Level::Alert
    } else if percent >= 85.0 {
        Level::Warn
    } else {
        Level::Ok
    }
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn expiry_label(days: i64) -> String {
    match days {
        d if d < 0 => format!("Expired {} ago", plural(-d, "day", "days")),
        0 => "Expires today".to_string(),
        d => format!("Expires in {}", plural(d, "day", "days")),
    }
}

fn sum_label(kind: &str, total: f64, locations: i64) -> String {
    let n = total as i64;
    match kind {
        "ACTIVITY" => format!("{} from {}", plural(n, "pick", "picks"), plural(locations, "location", "locations")),
        "TASKS" => format!("{} open across {}", plural(n, "task or exception", "tasks and exceptions"), plural(locations, "location", "locations")),
        "HOLDS" => format!("{} on hold", plural(n, "lot", "lots")),
        "TEMPERATURE" => format!("{} outside its temperature range", plural(n, "lot", "lots")),
        _ => format!("{:.2}", total),
    }
}

/// Hand-made locations placed on the published plan as SPACE objects.
async fn placed_spaces(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<HashMap<i64, String>> {
    let rows: Vec<(String, String)> = query_as(
        "SELECT o.object_key, o.props FROM layout_objects o JOIN layout_versions v ON v.id = o.version_id
         WHERE v.warehouse_id = ? AND v.status = 'PUBLISHED' AND o.kind = ?",
    )
    .bind(warehouse_id)
    .bind(Kind::Space.code())
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(key, props)| {
            let p: Props = serde_json::from_str(&props).unwrap_or_default();
            p.storage_id.map(|id| (id, key))
        })
        .collect())
}

async fn occupancy(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<HashMap<i64, Raw>> {
    // Pallet places used: the outermost pallets of the lots stored there (as on the floor map).
    let rows: Vec<(i64, i64, i64)> = query_as(
        "SELECT ss.id, ss.capacity,
            (SELECT COUNT(DISTINCT COALESCE(p.parent_id, l.pallet_id)) FROM lots l LEFT JOIN pallets p ON p.id = l.pallet_id
                WHERE l.storage_id = ss.id AND l.status = 'STORED' AND l.active)
         FROM storage_space ss WHERE ss.warehouse_id = ? AND ss.active AND ss.capacity > 0",
    )
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, cap, used)| {
            let level = occupancy_level(used as f64 / cap as f64 * 100.0);
            let label = if used == 0 { "Empty".to_string() } else { format!("{used} of {cap} pallet places") };
            (id, Raw { num: used as f64, den: cap as f64, label, level })
        })
        .collect())
}

async fn expiry(warehouse_id: i64, warn_days: i64, pool: &SqlitePool) -> FlowResult<HashMap<i64, Raw>> {
    let rows: Vec<(i64, f64, i64)> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT l.storage_id, MIN(julianday(date(l.item_best_by_date)) - julianday(date('now'))), COUNT(*)
         FROM lots l WHERE l.warehouse_id = ? AND l.storage_id IS NOT NULL AND l.item_best_by_date IS NOT NULL AND {IN_STOCK}
         GROUP BY l.storage_id"
    )))
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, days, lots)| {
            let d = days.floor() as i64;
            let level = if d <= 0 { Level::Alert } else if d <= warn_days { Level::Warn } else { Level::Ok };
            let label = format!("{} (earliest of {})", expiry_label(d), plural(lots, "lot", "lots"));
            (id, Raw { num: d as f64, den: 0.0, label, level })
        })
        .collect())
}

async fn activity(warehouse_id: i64, week: bool, pool: &SqlitePool) -> FlowResult<HashMap<i64, Raw>> {
    let since = if week { "-7 days" } else { "-1 day" };
    let rows: Vec<(i64, i64, i64)> = query_as(
        "SELECT from_storage_id, COUNT(*), COALESCE(SUM(ABS(qty_delta)), 0) FROM inventory_transactions
         WHERE warehouse_id = ? AND txn_type = 'PICK' AND from_storage_id IS NOT NULL AND julianday(created_at) >= julianday('now', ?)
         GROUP BY from_storage_id",
    )
    .bind(warehouse_id)
    .bind(since)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, picks, units)| (id, Raw { num: picks as f64, den: 0.0, label: format!("{}, {}", plural(picks, "pick", "picks"), plural(units, "unit", "units")), level: Level::None }))
        .collect())
}

async fn tasks(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<HashMap<i64, Raw>> {
    // Open work going from or to a location.
    let task_rows: Vec<(i64, i64)> = query_as(
        "SELECT storage_id, COUNT(*) FROM (
            SELECT from_storage_id AS storage_id FROM work_tasks
                WHERE warehouse_id = ? AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND from_storage_id IS NOT NULL
            UNION ALL
            SELECT to_storage_id FROM work_tasks
                WHERE warehouse_id = ? AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND to_storage_id IS NOT NULL
                  AND to_storage_id IS NOT from_storage_id)
         GROUP BY storage_id",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    // Open exceptions that point at something in a location: a lot (expiry, temperature,
    // cross-dock, ledger), a short-picked task, or a cycle count.
    let exception_rows: Vec<(i64, i64, i64)> = query_as(
        "SELECT storage_id, COUNT(*), MIN(level) FROM (
            SELECT l.storage_id, e.level FROM exceptions e JOIN lots l ON l.id = e.ref_id
                WHERE e.code IN (1, 6, 16, 17) AND e.status = 'NEW' AND e.active AND e.warehouse_id = ? AND l.storage_id IS NOT NULL
            UNION ALL
            SELECT t.from_storage_id, e.level FROM exceptions e JOIN work_tasks t ON t.id = e.ref_id
                WHERE e.code = 14 AND e.status = 'NEW' AND e.active AND e.warehouse_id = ? AND t.from_storage_id IS NOT NULL
            UNION ALL
            SELECT c.storage_id, e.level FROM exceptions e JOIN cycle_counts c ON c.id = e.ref_id
                WHERE e.code = 12 AND e.status = 'NEW' AND e.active AND e.warehouse_id = ?)
         GROUP BY storage_id",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    let mut counts: HashMap<i64, (i64, i64, Option<i64>)> = HashMap::new();
    for (id, n) in task_rows {
        counts.entry(id).or_default().0 += n;
    }
    for (id, n, level) in exception_rows {
        let e = counts.entry(id).or_default();
        e.1 += n;
        e.2 = Some(e.2.map_or(level, |l| l.min(level)));
    }
    Ok(counts
        .into_iter()
        .map(|(id, (t, e, worst))| {
            // Exception level 0 is an error.
            let level = match worst {
                Some(0) => Level::Alert,
                Some(_) => Level::Warn,
                None => Level::Ok,
            };
            let mut parts = Vec::new();
            if t > 0 {
                parts.push(plural(t, "open task", "open tasks"));
            }
            if e > 0 {
                parts.push(plural(e, "exception", "exceptions"));
            }
            (id, Raw { num: (t + e) as f64, den: 0.0, label: parts.join(", "), level })
        })
        .collect())
}

async fn holds(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<HashMap<i64, Raw>> {
    let rows: Vec<(i64, i64, String)> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT l.storage_id, COUNT(DISTINCT l.id), GROUP_CONCAT(DISTINCT h.reason)
         FROM lot_holds_v h JOIN lots l ON l.id = h.lot_id
         WHERE l.warehouse_id = ? AND l.storage_id IS NOT NULL AND {IN_STOCK}
         GROUP BY l.storage_id"
    )))
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, lots, reasons)| (id, Raw { num: lots as f64, den: 0.0, label: format!("{} on hold: {}", plural(lots, "lot", "lots"), reasons.replace(',', ", ")), level: Level::Alert }))
        .collect())
}

async fn temperature(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<HashMap<i64, Raw>> {
    let rows: Vec<(i64, i64, String)> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT l.storage_id, COUNT(*), GROUP_CONCAT(DISTINCT l.sku)
         FROM lots l JOIN storage_space ss ON ss.id = l.storage_id JOIN items i ON i.sku = l.sku
         WHERE l.warehouse_id = ? AND {IN_STOCK} AND ss.temperture IS NOT NULL
           AND ((i.temperture_min IS NOT NULL AND CAST(ss.temperture AS REAL) < CAST(i.temperture_min AS REAL))
             OR (i.temperture_max IS NOT NULL AND CAST(ss.temperture AS REAL) > CAST(i.temperture_max AS REAL)))
         GROUP BY l.storage_id"
    )))
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, lots, skus)| (id, Raw { num: lots as f64, den: 0.0, label: format!("{} out of range: {}", plural(lots, "lot", "lots"), skus.replace(',', ", ")), level: Level::Alert }))
        .collect())
}

async fn value(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<HashMap<i64, Raw>> {
    let rows: Vec<(i64, f64, i64)> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT l.storage_id, COALESCE(SUM(l.item_qty * c.unit_cost), 0), SUM(c.unit_cost IS NULL)
         FROM lots l LEFT JOIN lot_costs_v c ON c.lot_id = l.id
         WHERE l.warehouse_id = ? AND l.storage_id IS NOT NULL AND {IN_STOCK}
         GROUP BY l.storage_id"
    )))
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, total, uncosted)| {
            let mut label = format!("{total:.2}");
            if uncosted > 0 {
                label.push_str(&format!(" ({} without a cost)", plural(uncosted, "lot", "lots")));
            }
            (id, Raw { num: total, den: 0.0, label, level: Level::None })
        })
        .collect())
}

async fn replenishment(warehouse_id: i64, pool: &SqlitePool) -> FlowResult<HashMap<i64, Raw>> {
    let rows: Vec<(i64, String, i64, i64, i64)> = query_as(
        "SELECT f.storage_id, f.sku, f.min_qty, f.max_qty,
            COALESCE((SELECT SUM(l.item_qty) FROM lots l WHERE l.storage_id = f.storage_id AND l.sku = f.sku AND l.status = 'STORED' AND l.active), 0)
         FROM pick_faces f WHERE f.warehouse_id = ? AND f.active",
    )
    .bind(warehouse_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, sku, min, max, on_hand)| {
            let level = if on_hand <= 0 { Level::Alert } else if on_hand <= min { Level::Warn } else { Level::Ok };
            let label = format!("{sku}: {on_hand} of max {max} (min {min})");
            (id, Raw { num: on_hand as f64, den: max as f64, label, level })
        })
        .collect())
}
