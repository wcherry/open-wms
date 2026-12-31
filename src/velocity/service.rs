//! ABC velocity analysis (agent_docs/design.md §20.1).
//!
//! Per warehouse, each SKU's picks over `abc_window_days` come from the ledger: pick lines (PICK
//! rows of a pick, and kit builds consuming it as a component), base units and value picked, and
//! distinct orders. SKUs are ranked by `abc_basis` and classed by the share of the basis taken by
//! the SKUs ranked above them: A while that is below `abc_a_pct`, B below `abc_b_pct`, else C.
//! SKUs in stock with no picks are N. Tied SKUs share a rank and a class. A class can be locked
//! by hand; later runs keep it but update the numbers.

use std::collections::{BTreeMap, HashMap};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{AppState, FlowError, FlowResult};

pub mod basis {
    pub const PICK_LINES: &str = "PICK_LINES";
    pub const UNITS: &str = "UNITS";
    pub const VALUE: &str = "VALUE";
    pub const ALL: [&str; 3] = [PICK_LINES, UNITS, VALUE];
}

pub const CLASSES: [&str; 4] = ["A", "B", "C", "N"];

/// What a SKU did in the window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Movement {
    pub sku: String,
    pub pick_lines: i64,
    pub units: i64,
    pub value: f64,
    pub orders: i64,
}

impl Movement {
    fn metric(&self, basis: &str) -> f64 {
        match basis {
            basis::UNITS => self.units as f64,
            basis::VALUE => self.value,
            _ => self.pick_lines as f64,
        }
    }
}

/// A SKU's place: rank (ties share one), the share of the basis before it, and its class.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub sku: String,
    pub rank: i64,
    pub share_before: f64,
    pub class: &'static str,
}

/// Ranks and classes SKUs by `basis`. A SKU with no pick lines is N; one with picks but nothing
/// on the basis (no cost, say) is C.
pub fn classify(rows: &[Movement], basis: &str, a_pct: f64, b_pct: f64) -> Vec<Ranked> {
    let total: f64 = rows.iter().map(|r| r.metric(basis)).filter(|m| *m > 0.0).sum();
    let mut sorted: Vec<&Movement> = rows.iter().collect();
    sorted.sort_by(|x, y| y.metric(basis).partial_cmp(&x.metric(basis)).unwrap_or(std::cmp::Ordering::Equal).then_with(|| x.sku.cmp(&y.sku)));
    let mut out = Vec::with_capacity(rows.len());
    let mut before = 0.0;
    let mut group_metric = f64::NAN;
    let mut group_before = 0.0;
    let mut group_rank = 0;
    for (i, r) in sorted.iter().enumerate() {
        let m = r.metric(basis);
        if m != group_metric {
            group_metric = m;
            group_before = before;
            group_rank = i as i64 + 1;
        }
        before += m.max(0.0);
        let share = if total > 0.0 { group_before * 100.0 / total } else { 0.0 };
        let class = if r.pick_lines == 0 {
            "N"
        } else if m <= 0.0 {
            "C"
        } else if share < a_pct {
            "A"
        } else if share < b_pct {
            "B"
        } else {
            "C"
        };
        out.push(Ranked { sku: r.sku.clone(), rank: group_rank, share_before: (share * 100.0).round() / 100.0, class });
    }
    out
}

/// The warehouse's ABC settings.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AbcSettings {
    pub window_days: i64,
    /// PICK_LINES, UNITS or VALUE
    pub basis: String,
    pub a_pct: f64,
    pub b_pct: f64,
}

pub fn settings(app: &AppState, warehouse_id: i64) -> AbcSettings {
    let basis = app.get_setting_as_string_or_default(warehouse_id, "abc_basis", basis::PICK_LINES).trim().to_ascii_uppercase();
    let a = app.get_setting_as_i64_or_default(warehouse_id, "abc_a_pct", 80).clamp(1, 99) as f64;
    let b = (app.get_setting_as_i64_or_default(warehouse_id, "abc_b_pct", 95).clamp(1, 100) as f64).max(a);
    AbcSettings {
        window_days: app.get_setting_as_i64_or_default(warehouse_id, "abc_window_days", 90).clamp(1, 3650),
        basis: if basis::ALL.contains(&basis.as_str()) { basis } else { basis::PICK_LINES.to_string() },
        a_pct: a,
        b_pct: b,
    }
}

/// What each SKU did in the last `window_days` at the warehouse, and the SKUs in stock there.
pub async fn movements(conn: &mut SqliteConnection, warehouse_id: i64, window_days: i64) -> FlowResult<Vec<Movement>> {
    let since = format!("-{window_days} days");
    // A pick is one line; units and value come from the picked lot's row (a whole lot that was
    // picked, or the lot split off from it)
    let picks: Vec<(String, i64, i64, f64, i64)> = query_as(
        "SELECT t.sku, COUNT(DISTINCT t.ref_id),
                COALESCE(SUM(CASE WHEN t.to_status = 'PICKED' AND COALESCE(t.from_status, '') <> 'PICKED' THEN t.qty ELSE 0 END), 0),
                CAST(COALESCE(SUM(CASE WHEN t.to_status = 'PICKED' AND COALESCE(t.from_status, '') <> 'PICKED'
                    THEN t.qty * COALESCE(t.unit_cost, CAST(i.unit_cost AS REAL), 0) ELSE 0 END), 0) AS REAL),
                COUNT(DISTINCT ol.order_id)
         FROM inventory_transactions t
         LEFT JOIN items i ON i.sku = t.sku
         LEFT JOIN picks p ON p.id = t.ref_id
         LEFT JOIN order_lines ol ON ol.id = p.order_line_id
         WHERE t.warehouse_id = ? AND t.txn_type = 'PICK' AND t.ref_type = 'PICK' AND t.created_at >= datetime('now', ?)
           -- A pick put back (KI-67) was not demand
           AND NOT EXISTS (SELECT 1 FROM inventory_transactions u WHERE u.txn_type = 'UNPICK' AND u.ref_type = 'PICK' AND u.ref_id = t.ref_id)
         GROUP BY t.sku",
    )
    .bind(warehouse_id)
    .bind(&since)
    .fetch_all(&mut *conn)
    .await?;
    // Components consumed by kit builds count as picks of the component (§16.9)
    let kits: Vec<(String, i64, i64, f64)> = query_as(
        "SELECT t.sku, COUNT(DISTINCT t.ref_id), COALESCE(SUM(-t.qty_delta), 0),
                CAST(COALESCE(SUM(-t.qty_delta * COALESCE(t.unit_cost, CAST(i.unit_cost AS REAL), 0)), 0) AS REAL)
         FROM inventory_transactions t LEFT JOIN items i ON i.sku = t.sku
         WHERE t.warehouse_id = ? AND t.txn_type = 'KIT_BUILD' AND t.qty_delta < 0 AND t.created_at >= datetime('now', ?)
         GROUP BY t.sku",
    )
    .bind(warehouse_id)
    .bind(&since)
    .fetch_all(&mut *conn)
    .await?;
    let stocked: Vec<String> = query_scalar(
        "SELECT DISTINCT sku FROM lots WHERE warehouse_id = ? AND active AND item_qty > 0 AND status IN ('RECEIVED', 'STORED', 'PICKED')",
    )
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut by_sku: BTreeMap<String, Movement> = BTreeMap::new();
    for (sku, lines, units, value, orders) in picks {
        let m = by_sku.entry(sku.clone()).or_insert_with(|| Movement { sku, ..Default::default() });
        m.pick_lines += lines;
        m.units += units;
        m.value += value;
        m.orders += orders;
    }
    for (sku, lines, units, value) in kits {
        let m = by_sku.entry(sku.clone()).or_insert_with(|| Movement { sku, ..Default::default() });
        m.pick_lines += lines;
        m.units += units;
        m.value += value;
    }
    for sku in stocked {
        by_sku.entry(sku.clone()).or_insert_with(|| Movement { sku, ..Default::default() });
    }
    Ok(by_sku.into_values().collect())
}

/// What a run did.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VelocityRun {
    pub warehouse_id: i64,
    pub basis: String,
    pub window_days: i64,
    pub skus: i64,
    pub a: i64,
    pub b: i64,
    pub c: i64,
    pub n: i64,
    /// SKUs whose class changed
    pub changed: i64,
    pub computed_at: String,
}

/// Computes and stores the warehouse's velocity and classes. SKUs neither picked nor in stock
/// drop out, unless their class is locked.
pub async fn run(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64) -> FlowResult<VelocityRun> {
    let s = settings(app, warehouse_id);
    let rows = movements(conn, warehouse_id, s.window_days).await?;
    let ranked = classify(&rows, &s.basis, s.a_pct, s.b_pct);
    let movement: HashMap<&str, &Movement> = rows.iter().map(|m| (m.sku.as_str(), m)).collect();
    // To the millisecond, so the report can tell this run's changes from an earlier one's
    let now = Utc::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
    let existing: Vec<(String, String, bool)> = query_as("SELECT sku, abc_class, class_locked FROM item_velocity WHERE warehouse_id = ?")
        .bind(warehouse_id)
        .fetch_all(&mut *conn)
        .await?;
    let existing: HashMap<String, (String, bool)> = existing.into_iter().map(|(sku, c, l)| (sku, (c, l))).collect();
    let mut result = VelocityRun {
        warehouse_id,
        basis: s.basis.clone(),
        window_days: s.window_days,
        skus: ranked.len() as i64,
        a: 0,
        b: 0,
        c: 0,
        n: 0,
        changed: 0,
        computed_at: now.clone(),
    };
    for r in &ranked {
        let m = movement[r.sku.as_str()];
        let (old, locked) = existing.get(&r.sku).map(|(c, l)| (Some(c.as_str()), *l)).unwrap_or((None, false));
        let class = if locked { old.unwrap_or(r.class) } else { r.class };
        match class {
            "A" => result.a += 1,
            "B" => result.b += 1,
            "C" => result.c += 1,
            _ => result.n += 1,
        }
        query(
            "INSERT INTO item_velocity (warehouse_id, sku, window_days, pick_lines, units, value, orders, avg_daily_units, rank, share_before,
                abc_class, computed_class, class_locked, basis, computed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(warehouse_id, sku) DO UPDATE SET window_days = excluded.window_days, pick_lines = excluded.pick_lines,
                units = excluded.units, value = excluded.value, orders = excluded.orders, avg_daily_units = excluded.avg_daily_units,
                rank = excluded.rank, share_before = excluded.share_before, abc_class = excluded.abc_class,
                computed_class = excluded.computed_class, basis = excluded.basis, computed_at = excluded.computed_at",
        )
        .bind(warehouse_id)
        .bind(&r.sku)
        .bind(s.window_days)
        .bind(m.pick_lines)
        .bind(m.units)
        .bind((m.value * 100.0).round() / 100.0)
        .bind(m.orders)
        .bind(((m.units as f64 / s.window_days as f64) * 1000.0).round() / 1000.0)
        .bind(r.rank)
        .bind(r.share_before)
        .bind(class)
        .bind(r.class)
        .bind(locked)
        .bind(&s.basis)
        .bind(&now)
        .execute(&mut *conn)
        .await?;
        if old != Some(class) {
            result.changed += 1;
            query("INSERT INTO item_velocity_history (warehouse_id, sku, old_class, new_class, source, changed_at) VALUES (?, ?, ?, ?, 'RUN', ?)")
                .bind(warehouse_id)
                .bind(&r.sku)
                .bind(old)
                .bind(class)
                .bind(&now)
                .execute(&mut *conn)
                .await?;
        }
    }
    // Neither picked nor in stock any more
    let kept: Vec<&str> = ranked.iter().map(|r| r.sku.as_str()).collect();
    for (sku, (_, locked)) in &existing {
        if !locked && !kept.contains(&sku.as_str()) {
            query("DELETE FROM item_velocity WHERE warehouse_id = ? AND sku = ?").bind(warehouse_id).bind(sku).execute(&mut *conn).await?;
        }
    }
    Ok(result)
}

/// Runs every active warehouse (the nightly job).
pub async fn run_all(app: &AppState) -> FlowResult<Vec<VelocityRun>> {
    let warehouses: Vec<i64> = query_scalar("SELECT id FROM warehouses WHERE active ORDER BY id").fetch_all(&app.pool).await?;
    let mut out = Vec::new();
    for w in warehouses {
        let mut trans = crate::db::begin_write(&app.pool).await?;
        out.push(run(&mut trans, app, w).await?);
        trans.commit().await?;
    }
    Ok(out)
}

/// A SKU's velocity and class.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VelocityRow {
    pub warehouse_id: i64,
    pub sku: String,
    pub item_name: Option<String>,
    pub window_days: i64,
    pub pick_lines: i64,
    pub units: i64,
    /// Only with VIEW_FINANCIALS
    pub value: Option<f64>,
    pub orders: i64,
    pub avg_daily_units: f64,
    pub rank: i64,
    /// The share (%) of the basis taken by the SKUs ranked above it
    pub share_before: f64,
    /// A, B, C or N (no picks in the window)
    pub abc_class: String,
    /// The class the numbers give (differs when locked)
    pub computed_class: String,
    pub class_locked: bool,
    pub basis: String,
    pub computed_at: String,
}

const ROW_SELECT: &str = "SELECT v.warehouse_id, v.sku, i.name AS item_name, v.window_days, v.pick_lines, v.units, v.value, v.orders,
    v.avg_daily_units, v.rank, v.share_before, v.abc_class, v.computed_class, v.class_locked, v.basis,
    strftime('%Y-%m-%dT%H:%M:%SZ', v.computed_at) AS computed_at
    FROM item_velocity v LEFT JOIN items i ON i.sku = v.sku";

/// A page of velocity rows.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VelocityPage {
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub rows: Vec<VelocityRow>,
}

pub const PAGE_SIZE: i64 = 100;

/// The warehouse's rows by rank, optionally of one class or SKUs containing `sku`; page 0 is
/// every row (for CSV).
pub async fn list(conn: &mut SqliteConnection, warehouse_id: i64, class: Option<&str>, sku: Option<&str>, page: i64, show_value: bool) -> FlowResult<VelocityPage> {
    if let Some(c) = class
        && !CLASSES.contains(&c)
    {
        return Err(FlowError::Invalid(format!("class is one of {}", CLASSES.join(", "))));
    }
    let filter = " WHERE v.warehouse_id = ? AND (? IS NULL OR v.abc_class = ?) AND (? IS NULL OR v.sku LIKE '%' || ? || '%')";
    let total: i64 = query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM item_velocity v{filter}")))
        .bind(warehouse_id)
        .bind(class)
        .bind(class)
        .bind(sku)
        .bind(sku)
        .fetch_one(&mut *conn)
        .await?;
    let limit = if page <= 0 { -1 } else { PAGE_SIZE };
    let offset = if page <= 0 { 0 } else { (page - 1) * PAGE_SIZE };
    let mut rows: Vec<VelocityRow> = query_as(sqlx::AssertSqlSafe(format!(
        "{ROW_SELECT}{filter} ORDER BY v.abc_class = 'N', v.rank, v.sku LIMIT ? OFFSET ?"
    )))
    .bind(warehouse_id)
    .bind(class)
    .bind(class)
    .bind(sku)
    .bind(sku)
    .bind(limit)
    .bind(offset)
    .fetch_all(&mut *conn)
    .await?;
    if !show_value {
        rows.iter_mut().for_each(|r| r.value = None);
    }
    Ok(VelocityPage { total, page: page.max(1), page_size: if page <= 0 { total } else { PAGE_SIZE }, rows })
}

pub async fn find(conn: &mut SqliteConnection, warehouse_id: i64, sku: &str) -> FlowResult<Option<VelocityRow>> {
    Ok(query_as(sqlx::AssertSqlSafe(format!("{ROW_SELECT} WHERE v.warehouse_id = ? AND v.sku = ?")))
        .bind(warehouse_id)
        .bind(sku)
        .fetch_optional(&mut *conn)
        .await?)
}

/// Locking a class by hand (`abcClass`), or unlocking it (null).
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClassDto {
    /// A, B, C or N to lock it; null to unlock (the computed class applies again)
    pub abc_class: Option<String>,
}

/// Locks or unlocks a SKU's class. A SKU not yet ranked gets a row with no movement.
pub async fn set_class(conn: &mut SqliteConnection, warehouse_id: i64, sku: &str, dto: &ClassDto, user_id: i64) -> FlowResult<()> {
    let known: Option<i64> = query_scalar("SELECT id FROM items WHERE sku = ?").bind(sku).fetch_optional(&mut *conn).await?;
    if known.is_none() {
        return Err(FlowError::NotFound(format!("Item {sku}")));
    }
    let wanted = match dto.abc_class.as_deref().map(|c| c.trim().to_ascii_uppercase()) {
        Some(c) if CLASSES.contains(&c.as_str()) => Some(c),
        Some(_) => return Err(FlowError::Invalid(format!("abcClass is one of {} (or null to unlock)", CLASSES.join(", ")))),
        None => None,
    };
    let old: Option<(String, String)> = query_as("SELECT abc_class, computed_class FROM item_velocity WHERE warehouse_id = ? AND sku = ?")
        .bind(warehouse_id)
        .bind(sku)
        .fetch_optional(&mut *conn)
        .await?;
    let new_class = match (&wanted, &old) {
        (Some(c), _) => c.clone(),
        (None, Some((_, computed))) => computed.clone(),
        (None, None) => return Ok(()),
    };
    if old.is_none() {
        let window = query_scalar::<_, String>("SELECT value FROM settings WHERE name = 'abc_window_days' AND warehouse_id IN (?, 0) ORDER BY warehouse_id DESC LIMIT 1")
            .bind(warehouse_id)
            .fetch_optional(&mut *conn)
            .await?
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(90);
        query(
            "INSERT INTO item_velocity (warehouse_id, sku, window_days, rank, abc_class, computed_class, class_locked, basis, locked_by, locked_at)
             VALUES (?, ?, ?, 0, ?, 'N', true, 'PICK_LINES', ?, CURRENT_TIMESTAMP)",
        )
        .bind(warehouse_id)
        .bind(sku)
        .bind(window)
        .bind(&new_class)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    } else {
        query(
            "UPDATE item_velocity SET abc_class = ?, class_locked = ?, locked_by = ?, locked_at = CASE WHEN ? THEN CURRENT_TIMESTAMP END
             WHERE warehouse_id = ? AND sku = ?",
        )
        .bind(&new_class)
        .bind(wanted.is_some())
        .bind(wanted.as_ref().map(|_| user_id))
        .bind(wanted.is_some())
        .bind(warehouse_id)
        .bind(sku)
        .execute(&mut *conn)
        .await?;
    }
    if old.as_ref().map(|o| o.0.as_str()) != Some(new_class.as_str()) {
        query(
            "INSERT INTO item_velocity_history (warehouse_id, sku, old_class, new_class, source, changed_by, changed_at)
             VALUES (?, ?, ?, ?, 'MANUAL', ?, strftime('%Y-%m-%d %H:%M:%f', 'now'))",
        )
            .bind(warehouse_id)
            .bind(sku)
            .bind(old.map(|o| o.0))
            .bind(&new_class)
            .bind(user_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// One class in the ABC report.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClassSummary {
    pub abc_class: String,
    pub skus: i64,
    pub pick_lines: i64,
    pub units: i64,
    /// Only with VIEW_FINANCIALS
    pub value: Option<f64>,
    /// % of all pick lines
    pub share_of_lines: f64,
    /// % of all units picked
    pub share_of_units: f64,
}

/// A point of the Pareto curve: after the SKUs up to this rank, this share of the basis.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParetoPoint {
    pub rank: i64,
    pub sku: String,
    pub abc_class: String,
    /// % of the basis taken by SKUs up to this one
    pub cumulative_pct: f64,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClassChange {
    pub sku: String,
    pub old_class: Option<String>,
    pub new_class: String,
    /// RUN or MANUAL
    pub source: String,
    pub changed_at: String,
}

/// The ABC report (design.md §20.1).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AbcReport {
    pub warehouse_id: i64,
    pub settings: AbcSettings,
    /// When the classes were last computed; null before the first run
    pub computed_at: Option<String>,
    pub classes: Vec<ClassSummary>,
    pub pareto: Vec<ParetoPoint>,
    /// Class changes made by the last run, and by hand since
    pub changes: Vec<ClassChange>,
}

pub async fn report(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64, show_value: bool) -> FlowResult<AbcReport> {
    let s = settings(app, warehouse_id);
    let computed_at: Option<String> = query_scalar("SELECT MAX(computed_at) FROM item_velocity WHERE warehouse_id = ?").bind(warehouse_id).fetch_one(&mut *conn).await?;
    let sums: Vec<(String, i64, i64, i64, f64)> = query_as(
        "SELECT abc_class, COUNT(*), COALESCE(SUM(pick_lines), 0), COALESCE(SUM(units), 0), CAST(COALESCE(SUM(value), 0) AS REAL) FROM item_velocity WHERE warehouse_id = ? GROUP BY abc_class",
    )
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    let lines: i64 = sums.iter().map(|r| r.2).sum();
    let units: i64 = sums.iter().map(|r| r.3).sum();
    let pct = |part: i64, all: i64| if all > 0 { ((part as f64 * 1000.0 / all as f64).round()) / 10.0 } else { 0.0 };
    let classes = CLASSES
        .iter()
        .map(|c| {
            let r = sums.iter().find(|r| r.0 == *c);
            ClassSummary {
                abc_class: c.to_string(),
                skus: r.map(|r| r.1).unwrap_or(0),
                pick_lines: r.map(|r| r.2).unwrap_or(0),
                units: r.map(|r| r.3).unwrap_or(0),
                value: show_value.then(|| r.map(|r| (r.4 * 100.0).round() / 100.0).unwrap_or(0.0)),
                share_of_lines: pct(r.map(|r| r.2).unwrap_or(0), lines),
                share_of_units: pct(r.map(|r| r.3).unwrap_or(0), units),
            }
        })
        .collect();
    let metric_col = match s.basis.as_str() {
        basis::UNITS => "units",
        basis::VALUE => "value",
        _ => "pick_lines",
    };
    let ranked: Vec<(i64, String, String, f64)> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT rank, sku, abc_class, CAST({metric_col} AS REAL) FROM item_velocity WHERE warehouse_id = ? AND {metric_col} > 0 ORDER BY {metric_col} DESC, sku"
    )))
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    let total: f64 = ranked.iter().map(|r| r.3).sum();
    let mut running = 0.0;
    let pareto = ranked
        .into_iter()
        .map(|(rank, sku, class, m)| {
            running += m;
            ParetoPoint { rank, sku, abc_class: class, cumulative_pct: if total > 0.0 { (running * 1000.0 / total).round() / 10.0 } else { 0.0 } }
        })
        .collect();
    let changes: Vec<ClassChange> = query_as(
        "SELECT sku, old_class, new_class, source, strftime('%Y-%m-%dT%H:%M:%SZ', changed_at) AS changed_at FROM item_velocity_history
         WHERE warehouse_id = ? AND changed_at >= COALESCE((SELECT MAX(computed_at) FROM item_velocity WHERE warehouse_id = ?), '')
         ORDER BY changed_at DESC, sku LIMIT 500",
    )
    .bind(warehouse_id)
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(AbcReport { warehouse_id, settings: s, computed_at: computed_at.map(|c| format!("{}Z", c.replace(' ', "T").chars().take(19).collect::<String>())), classes, pareto, changes })
}

/// A suggested min and max for a pick face, from demand.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FaceSuggestion {
    pub face_id: i64,
    pub storage_id: i64,
    pub storage_name: String,
    pub sku: String,
    pub abc_class: String,
    pub avg_daily_units: f64,
    /// Now, in base units
    pub min_qty: i64,
    pub max_qty: i64,
    /// `avgDailyUnits` × `face_min_days`, rounded up
    pub suggested_min: i64,
    /// `avgDailyUnits` × `face_max_days`, rounded up, at most what fits
    pub suggested_max: i64,
    /// Base units that fit in the location, when its size and the unit's are known
    pub fits_units: Option<i64>,
    /// The max was lowered to what fits
    pub capped: bool,
}

/// The suggestion for one face; `fits` is how many base units the location holds when known.
pub fn suggest(avg_daily_units: f64, min_days: f64, max_days: f64, fits: Option<i64>) -> (i64, i64, bool) {
    let min = (avg_daily_units * min_days).ceil().max(0.0) as i64;
    let mut max = ((avg_daily_units * max_days).ceil() as i64).max(min).max(1);
    let mut capped = false;
    if let Some(f) = fits
        && f > 0
        && max > f
    {
        max = f;
        capped = true;
    }
    (min.min(max), max, capped)
}

/// Suggested min and max for every active pick face whose SKU was picked in the window.
pub async fn face_suggestions(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64) -> FlowResult<Vec<FaceSuggestion>> {
    let min_days = app.get_setting_as_i64_or_default(warehouse_id, "face_min_days", 1).max(0) as f64;
    let max_days = app.get_setting_as_i64_or_default(warehouse_id, "face_max_days", 3).max(1) as f64;
    #[allow(clippy::type_complexity)]
    let faces: Vec<(i64, i64, String, String, i64, i64, String, f64, f64, Option<f64>)> = query_as(
        "SELECT f.id, f.storage_id, ss.name, f.sku, f.min_qty, f.max_qty, v.abc_class, v.avg_daily_units,
                CAST(ss.shelf_width AS REAL) * CAST(ss.shelf_height AS REAL) * CAST(ss.shelf_depth AS REAL),
                (SELECT CAST(COALESCE(u.width, i.default_uom_width) AS REAL) * CAST(COALESCE(u.height, i.default_uom_height) AS REAL)
                        * CAST(COALESCE(u.depth, i.default_uom_depth) AS REAL)
                 FROM items i LEFT JOIN item_uoms u ON u.item_id = i.id AND u.is_base AND u.active WHERE i.sku = f.sku)
         FROM pick_faces f JOIN storage_space ss ON ss.id = f.storage_id
         JOIN item_velocity v ON v.warehouse_id = f.warehouse_id AND v.sku = f.sku
         WHERE f.warehouse_id = ? AND f.active AND v.avg_daily_units > 0
         ORDER BY v.rank, ss.name",
    )
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(faces
        .into_iter()
        .map(|(face_id, storage_id, storage_name, sku, min_qty, max_qty, abc_class, avg, location, unit)| {
            let fits = match unit {
                Some(u) if u > 0.0 && location > 0.0 => Some((location / u).floor() as i64),
                _ => None,
            };
            let (suggested_min, suggested_max, capped) = suggest(avg, min_days, max_days, fits);
            FaceSuggestion { face_id, storage_id, storage_name, sku, abc_class, avg_daily_units: avg, min_qty, max_qty, suggested_min, suggested_max, fits_units: fits, capped }
        })
        .collect())
}

/// The cycle count interval of a location from the classes of the SKUs stored in it: the
/// shortest among them, a class at 0 left out; None when every class there is off.
pub fn interval_for(classes: &[String], base: i64, by_class: &HashMap<&str, i64>) -> Option<i64> {
    let held: Vec<&str> = if classes.is_empty() { vec!["N"] } else { classes.iter().map(String::as_str).collect() };
    held.iter().map(|c| by_class.get(c).copied().unwrap_or(base)).filter(|d| *d > 0).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(sku: &str, lines: i64, units: i64, value: f64) -> Movement {
        Movement { sku: sku.into(), pick_lines: lines, units, value, orders: 0 }
    }

    fn classes(r: &[Ranked]) -> Vec<(&str, i64, &str)> {
        r.iter().map(|x| (x.sku.as_str(), x.rank, x.class)).collect()
    }

    #[test]
    fn classes_by_cumulative_share_with_ties_and_no_picks() {
        // 100 lines: S1 50, S2 30, S3 10, S4 5, S5 5, S6 0 (in stock)
        let rows = vec![m("S1", 50, 1, 0.0), m("S2", 30, 2, 0.0), m("S3", 10, 3, 0.0), m("S4", 5, 4, 0.0), m("S5", 5, 900, 0.0), m("S6", 0, 0, 0.0)];
        let r = classify(&rows, basis::PICK_LINES, 80.0, 95.0);
        // Before S1 0 %, S2 50 %, S3 80 %, S4 and S5 (tied) 90 %
        assert_eq!(classes(&r), vec![("S1", 1, "A"), ("S2", 2, "A"), ("S3", 3, "B"), ("S4", 4, "B"), ("S5", 4, "B"), ("S6", 6, "N")]);
        assert_eq!(r[2].share_before, 80.0);
        // By units S5 is the fast one
        let r = classify(&rows, basis::UNITS, 80.0, 95.0);
        assert_eq!(classes(&r)[0], ("S5", 1, "A"));
        assert_eq!(classes(&r)[1].2, "C", "S4's 4 units come after 900 of 910");
        // By value nothing has a cost: picked SKUs are C, the unpicked N
        let r = classify(&rows, basis::VALUE, 80.0, 95.0);
        assert!(r.iter().all(|x| x.class == if x.sku == "S6" { "N" } else { "C" }), "{r:?}");
        // All tied: everything A
        let r = classify(&[m("X", 3, 0, 0.0), m("Y", 3, 0, 0.0)], basis::PICK_LINES, 80.0, 95.0);
        assert_eq!(classes(&r), vec![("X", 1, "A"), ("Y", 1, "A")]);
        assert!(classify(&[], basis::PICK_LINES, 80.0, 95.0).is_empty());
    }

    #[test]
    fn face_suggestions_round_up_and_are_capped_by_fit() {
        assert_eq!(suggest(2.5, 1.0, 3.0, None), (3, 8, false));
        assert_eq!(suggest(2.5, 1.0, 3.0, Some(5)), (3, 5, true));
        assert_eq!(suggest(10.0, 1.0, 3.0, Some(4)), (4, 4, true));
        assert_eq!(suggest(0.1, 0.0, 3.0, None), (0, 1, false));
    }

    #[test]
    fn a_location_is_counted_by_its_fastest_class() {
        let by: HashMap<&str, i64> = [("A", 30), ("B", 60), ("C", 0)].into_iter().collect();
        assert_eq!(interval_for(&["B".into(), "A".into()], 45, &by), Some(30));
        assert_eq!(interval_for(&["N".into()], 45, &by), Some(45));
        assert_eq!(interval_for(&[], 45, &by), Some(45));
        assert_eq!(interval_for(&["C".into()], 45, &by), None, "C counts are off");
        assert_eq!(interval_for(&["C".into(), "B".into()], 45, &by), Some(60));
    }
}
