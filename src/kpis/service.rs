//! Standard warehouse KPIs (agent_docs/design.md §22.1).
//!
//! Each KPI has one definition here (decision D1) and is computed live from its source records
//! on every request (decision D2): one query returns the records in the range, each with its
//! numerator and denominator (or, for medians, its value), and the records are put into the
//! warehouse's local days, weeks or months here, so a week is computed from its records, never by
//! averaging days. Answers are kept in memory for `kpi_cache_seconds`; nothing is stored.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{db_time, local_to_utc, warehouse_tz, AppState, FlowError, FlowResult};

/// How a KPI's records make its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agg {
    /// Σ numerators ÷ Σ denominators (× 100 for a percent)
    Ratio,
    /// The median of the records' values
    Median,
}

/// One KPI: what it means, and the query behind it.
pub struct Def {
    pub id: &'static str,
    /// Stable number, used in exception 34's reference
    pub index: i64,
    pub name: &'static str,
    pub formula: &'static str,
    /// percent, hours or per_hour
    pub unit: &'static str,
    pub higher_is_better: bool,
    pub agg: Agg,
    /// The records it is computed from
    pub source: &'static str,
    /// What the drill-down lists
    pub records: &'static str,
    /// Columns `at, num, den, ref_type, ref_id, label, due`; `?1` and `?2` the range (UTC times,
    /// or local dates when `date_only`), `?3` the warehouse (0 = all). `{GRACE}` is replaced.
    sql: &'static str,
    /// The records are local days already (snapshots)
    date_only: bool,
    /// The numerator is 1 when the record's local day is on or before its `due` date
    by_due: bool,
}

const SHIPPED_ORDERS: &str = "WITH shipped AS (
    SELECT o.id, o.order_number, o.created_at, o.requested_ship_date, datetime(MAX(l.completed_at)) AS at
    FROM orders o
    JOIN order_lines ol ON ol.order_id = o.id AND ol.active
    JOIN picks p ON p.order_line_id = ol.id AND p.status = 'PICKED' AND p.active
    JOIN loads l ON l.id = p.load_id AND l.load_type = 'SHIPPING' AND l.status = 'COMPLETED'
    WHERE o.status = 'SHIPPED' AND o.active AND (?3 = 0 OR o.warehouse_id = ?3)
    GROUP BY o.id
)";

const FIRST_SHIPMENTS: &str = "WITH s AS (
    SELECT p.order_line_id AS line_id, l.completed_at AS c, SUM(p.qty) AS q
    FROM picks p JOIN loads l ON l.id = p.load_id AND l.load_type = 'SHIPPING' AND l.status = 'COMPLETED'
    WHERE p.status = 'PICKED' AND p.active AND p.order_line_id IS NOT NULL AND datetime(l.completed_at) < ?2
    GROUP BY p.order_line_id, l.id
), f AS (SELECT line_id, MIN(c) AS first FROM s GROUP BY line_id),
fq AS (SELECT f.line_id, f.first, (SELECT SUM(q) FROM s WHERE s.line_id = f.line_id AND s.c = f.first) AS q FROM f)";

pub const DEFS: [Def; 13] = [
    Def {
        id: "dock_to_stock",
        index: 1,
        name: "Dock-to-stock time",
        formula: "Median hours from a receiving load's arrival to the putaway of each pallet on it",
        unit: "hours",
        higher_is_better: false,
        agg: Agg::Median,
        source: "Receiving loads' arrival time; PUTAWAY ledger rows",
        records: "Pallets put away, by their first putaway",
        sql: "SELECT datetime(MIN(t.created_at)) AS at, (julianday(MIN(t.created_at)) - julianday(l.actual_delivery)) * 24.0 AS num, 1.0 AS den,
                'PALLET' AS ref_type, p.id AS ref_id, p.scan_code AS label, NULL AS due
            FROM inventory_transactions t
            JOIN pallets p ON p.id = t.ref_id
            JOIN loads l ON l.id = p.load_id
            WHERE t.txn_type = 'PUTAWAY' AND t.ref_type = 'PALLET' AND l.load_type = 'RECEIVING' AND l.actual_delivery IS NOT NULL
              AND (?3 = 0 OR l.warehouse_id = ?3) AND datetime(t.created_at) < ?2
            GROUP BY p.id
            HAVING at >= ?1 AND at < ?2 AND num >= 0",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "receipt_accuracy",
        index: 2,
        name: "Receipt accuracy",
        formula: "Lines received as expected ÷ lines received",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Receipt reports of completed receiving loads",
        records: "Receiving loads, by when their receipt was completed",
        sql: "SELECT datetime(r.created_at) AS at, CAST(r.lines_as_expected AS REAL) AS num, CAST(r.lines AS REAL) AS den,
                'LOAD' AS ref_type, r.load_id AS ref_id, l.reference_number AS label, NULL AS due
            FROM receipt_reports r JOIN loads l ON l.id = r.load_id
            WHERE r.lines > 0 AND (?3 = 0 OR r.warehouse_id = ?3) AND datetime(r.created_at) >= ?1 AND datetime(r.created_at) < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "order_cycle_time",
        index: 3,
        name: "Order cycle time",
        formula: "Median hours from order creation to ship confirmation (the last of its stock leaving)",
        unit: "hours",
        higher_is_better: false,
        agg: Agg::Median,
        source: "Orders; completed shipping loads",
        records: "Orders shipped",
        sql: "{SHIPPED} SELECT at, (julianday(at) - julianday(created_at)) * 24.0 AS num, 1.0 AS den,
                'ORDER' AS ref_type, id AS ref_id, order_number AS label, NULL AS due
            FROM shipped WHERE at >= ?1 AND at < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "on_time_shipment",
        index: 4,
        name: "On-time shipment",
        formula: "Orders shipped on or before the requested ship date ÷ orders shipped (orders without one left out)",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Orders' requested ship date; completed shipping loads",
        records: "Orders shipped with a requested ship date",
        sql: "{SHIPPED} SELECT at, 0.0 AS num, 1.0 AS den, 'ORDER' AS ref_type, id AS ref_id, order_number AS label, date(requested_ship_date) AS due
            FROM shipped WHERE requested_ship_date IS NOT NULL AND at >= ?1 AND at < ?2",
        date_only: false,
        by_due: true,
    },
    Def {
        id: "fill_rate_line",
        index: 5,
        name: "Fill rate (lines)",
        formula: "Order lines shipped complete on their first shipment ÷ order lines shipped",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Order lines; picks on completed shipping loads",
        records: "Order lines, by their first shipment",
        sql: "{FIRST} SELECT datetime(fq.first) AS at, CASE WHEN fq.q >= x.qty_ordered THEN 1.0 ELSE 0.0 END AS num, 1.0 AS den,
                'ORDER_LINE' AS ref_type, x.id AS ref_id, o.order_number || ' line ' || x.line_number AS label, NULL AS due
            FROM fq JOIN order_lines x ON x.id = fq.line_id JOIN orders o ON o.id = x.order_id
            WHERE (?3 = 0 OR o.warehouse_id = ?3) AND datetime(fq.first) >= ?1 AND datetime(fq.first) < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "fill_rate_unit",
        index: 6,
        name: "Fill rate (units)",
        formula: "Units shipped on each line's first shipment ÷ units ordered",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Order lines; picks on completed shipping loads",
        records: "Order lines, by their first shipment",
        sql: "{FIRST} SELECT datetime(fq.first) AS at, CAST(MIN(fq.q, x.qty_ordered) AS REAL) AS num, CAST(x.qty_ordered AS REAL) AS den,
                'ORDER_LINE' AS ref_type, x.id AS ref_id, o.order_number || ' line ' || x.line_number AS label, NULL AS due
            FROM fq JOIN order_lines x ON x.id = fq.line_id JOIN orders o ON o.id = x.order_id
            WHERE x.qty_ordered > 0 AND (?3 = 0 OR o.warehouse_id = ?3) AND datetime(fq.first) >= ?1 AND datetime(fq.first) < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "order_accuracy",
        index: 7,
        name: "Order accuracy",
        formula: "Orders shipped with no short pick and no WRONG_ITEM return ÷ orders shipped",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Orders shipped; short pick tasks; RMA lines with reason WRONG_ITEM",
        records: "Orders shipped (0 = a short pick or a wrong-item return)",
        sql: "{SHIPPED} SELECT at,
                CASE WHEN EXISTS (SELECT 1 FROM work_tasks w WHERE w.order_id = shipped.id AND w.short_qty > 0)
                       OR EXISTS (SELECT 1 FROM work_tasks w JOIN picks pk ON pk.id = w.pick_id JOIN order_lines x ON x.id = pk.order_line_id
                                  WHERE x.order_id = shipped.id AND w.short_qty > 0)
                       OR EXISTS (SELECT 1 FROM rmas r JOIN rma_lines rl ON rl.rma_id = r.id
                                  WHERE r.order_id = shipped.id AND rl.return_reason = 'WRONG_ITEM' AND r.status != 'CANCELLED')
                     THEN 0.0 ELSE 1.0 END AS num, 1.0 AS den,
                'ORDER' AS ref_type, id AS ref_id, order_number AS label, NULL AS due
            FROM shipped WHERE at >= ?1 AND at < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "pick_rate_lines",
        index: 8,
        name: "Pick rate (lines)",
        formula: "Lines picked ÷ direct hours on pick tasks",
        unit: "per_hour",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Finished pick tasks and their timed seconds (Group F)",
        records: "Pick tasks finished",
        sql: "SELECT datetime(t.finished_at) AS at, CAST(COALESCE(t.lines, 1) AS REAL) AS num, t.actual_seconds / 3600.0 AS den,
                'WORK_TASK' AS ref_type, t.id AS ref_id, 'Pick task ' || t.id AS label, NULL AS due
            FROM work_tasks t
            WHERE t.kind = 'PICK' AND t.status = 'DONE' AND t.actual_seconds > 0 AND (?3 = 0 OR t.warehouse_id = ?3)
              AND datetime(t.finished_at) >= ?1 AND datetime(t.finished_at) < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "pick_rate_units",
        index: 9,
        name: "Pick rate (units)",
        formula: "Units picked ÷ direct hours on pick tasks",
        unit: "per_hour",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Finished pick tasks and their timed seconds (Group F)",
        records: "Pick tasks finished",
        sql: "SELECT datetime(t.finished_at) AS at, CAST(COALESCE(t.units, t.qty, 0) AS REAL) AS num, t.actual_seconds / 3600.0 AS den,
                'WORK_TASK' AS ref_type, t.id AS ref_id, 'Pick task ' || t.id AS label, NULL AS due
            FROM work_tasks t
            WHERE t.kind = 'PICK' AND t.status = 'DONE' AND t.actual_seconds > 0 AND (?3 = 0 OR t.warehouse_id = ?3)
              AND datetime(t.finished_at) >= ?1 AND datetime(t.finished_at) < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "inventory_accuracy_locations",
        index: 10,
        name: "Inventory accuracy (locations)",
        formula: "Counted locations with no variance ÷ counted locations",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Submitted cycle counts",
        records: "Cycle counts (0 = a variance)",
        sql: "SELECT datetime(c.counted_at) AS at,
                CASE WHEN EXISTS (SELECT 1 FROM cycle_count_lines x WHERE x.cycle_count_id = c.id AND x.counted_qty IS NOT NULL AND x.counted_qty != x.expected_qty)
                     THEN 0.0 ELSE 1.0 END AS num, 1.0 AS den,
                'CYCLE_COUNT' AS ref_type, c.id AS ref_id, s.name AS label, NULL AS due
            FROM cycle_counts c LEFT JOIN storage_space s ON s.id = c.storage_id
            WHERE c.status = 'COUNTED' AND c.counted_at IS NOT NULL AND (?3 = 0 OR c.warehouse_id = ?3)
              AND datetime(c.counted_at) >= ?1 AND datetime(c.counted_at) < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "inventory_accuracy_units",
        index: 11,
        name: "Inventory accuracy (units)",
        formula: "1 − absolute unit variance ÷ units counted",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Submitted cycle count lines",
        records: "Cycle counts with the units counted and their variance",
        sql: "SELECT at, den - var AS num, den, ref_type, ref_id, label, due FROM (
                SELECT datetime(c.counted_at) AS at,
                    CAST((SELECT COALESCE(SUM(x.counted_qty), 0) FROM cycle_count_lines x WHERE x.cycle_count_id = c.id AND x.counted_qty IS NOT NULL) AS REAL) AS den,
                    CAST((SELECT COALESCE(SUM(ABS(x.counted_qty - x.expected_qty)), 0) FROM cycle_count_lines x WHERE x.cycle_count_id = c.id AND x.counted_qty IS NOT NULL) AS REAL) AS var,
                    'CYCLE_COUNT' AS ref_type, c.id AS ref_id, s.name AS label, NULL AS due
                FROM cycle_counts c LEFT JOIN storage_space s ON s.id = c.storage_id
                WHERE c.status = 'COUNTED' AND c.counted_at IS NOT NULL AND (?3 = 0 OR c.warehouse_id = ?3)
                  AND datetime(c.counted_at) >= ?1 AND datetime(c.counted_at) < ?2
            ) WHERE den > 0",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "appointment_on_time",
        index: 12,
        name: "Appointment on-time",
        formula: "Arrivals within the grace period (appointment_grace_min) of their appointment ÷ arrivals",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Dock appointments' arrival times (Group D)",
        records: "Appointments that arrived",
        sql: "SELECT datetime(a.arrived_at) AS at, CASE WHEN ABS(COALESCE(a.arrival_minutes, 0)) <= {GRACE} THEN 1.0 ELSE 0.0 END AS num, 1.0 AS den,
                'APPOINTMENT' AS ref_type, a.id AS ref_id, a.reference AS label, NULL AS due
            FROM dock_appointments a
            WHERE a.arrived_at IS NOT NULL AND (?3 = 0 OR a.warehouse_id = ?3) AND datetime(a.arrived_at) >= ?1 AND datetime(a.arrived_at) < ?2",
        date_only: false,
        by_due: false,
    },
    Def {
        id: "space_utilization",
        index: 13,
        name: "Space utilization",
        formula: "Positions used ÷ positions available, at each day's snapshot",
        unit: "percent",
        higher_is_better: true,
        agg: Agg::Ratio,
        source: "Daily space snapshots (Group E)",
        records: "Each warehouse's snapshot of the day",
        sql: "SELECT s.snapshot_on AS at, CAST(SUM(s.positions_used) AS REAL) AS num, CAST(SUM(s.positions_capacity) AS REAL) AS den,
                'WAREHOUSE' AS ref_type, s.warehouse_id AS ref_id, w.name AS label, NULL AS due
            FROM space_snapshots s JOIN warehouses w ON w.id = s.warehouse_id
            WHERE (?3 = 0 OR s.warehouse_id = ?3) AND s.snapshot_on >= ?1 AND s.snapshot_on <= ?2
            GROUP BY s.warehouse_id, s.snapshot_on HAVING den > 0",
        date_only: true,
        by_due: false,
    },
];

pub fn def(id: &str) -> FlowResult<&'static Def> {
    DEFS.iter().find(|d| d.id == id).ok_or_else(|| FlowError::NotFound(format!("KPI {id}")))
}

// ------------------------------------------------------------------------------ shapes

/// A KPI's definition, as the app shows it next to the number.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KpiDefinition {
    pub id: String,
    pub name: String,
    pub formula: String,
    /// percent, hours or per_hour
    pub unit: String,
    pub higher_is_better: bool,
    /// ratio or median
    pub aggregate: String,
    pub source: String,
    /// What the drill-down lists
    pub records: String,
}

impl From<&Def> for KpiDefinition {
    fn from(d: &Def) -> Self {
        KpiDefinition {
            id: d.id.to_string(),
            name: d.name.to_string(),
            formula: d.formula.to_string(),
            unit: d.unit.to_string(),
            higher_is_better: d.higher_is_better,
            aggregate: if d.agg == Agg::Median { "median" } else { "ratio" }.to_string(),
            source: d.source.to_string(),
            records: d.records.to_string(),
        }
    }
}

/// A KPI's value for one bucket (a day, a week from its Monday, or a month from its first day).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KpiPoint {
    /// The bucket's first day, in the warehouse's time zone
    pub bucket: NaiveDate,
    /// None when the bucket has no records (no value, not zero)
    pub value: Option<f64>,
    pub numerator: f64,
    pub denominator: f64,
    /// Records behind it
    pub count: i64,
}

/// One KPI over a range.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KpiSeries {
    pub kpi: String,
    pub name: String,
    pub unit: String,
    pub higher_is_better: bool,
    pub target: Option<f64>,
    pub warning: Option<f64>,
    /// The whole range, from its records
    pub total: KpiPoint,
    /// good, warning or bad: the total against the target and warning level (None without a target)
    pub status: Option<String>,
    pub points: Vec<KpiPoint>,
}

/// Every KPI for a warehouse and range (`GET /kpis`).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KpiReport {
    pub warehouse_id: i64,
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// day, week or month
    pub grain: String,
    pub time_zone: String,
    pub kpis: Vec<KpiSeries>,
}

/// A record behind a KPI value (the drill-down).
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KpiRecord {
    /// When it counts (UTC), or the local day for snapshots
    pub at: String,
    #[sqlx(rename = "num")]
    pub numerator: f64,
    #[sqlx(rename = "den")]
    pub denominator: f64,
    /// ORDER, ORDER_LINE, PALLET, LOAD, WORK_TASK, CYCLE_COUNT, APPOINTMENT or WAREHOUSE
    pub ref_type: String,
    pub ref_id: i64,
    pub label: Option<String>,
    /// On-time shipment: the requested ship date
    pub due: Option<String>,
}

/// The records behind one day's value.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KpiDrill {
    pub kpi: KpiDefinition,
    pub day: NaiveDate,
    pub point: KpiPoint,
    pub records: Vec<KpiRecord>,
}

/// A KPI's target and warning level for a warehouse.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KpiTarget {
    pub kpi: String,
    pub name: String,
    pub unit: String,
    pub higher_is_better: bool,
    pub target: Option<f64>,
    pub warning: Option<f64>,
    /// The warehouse it is set for (0 = the default for every warehouse)
    pub set_for: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KpiTargetDto {
    /// 0 = the default for every warehouse
    #[serde(default)]
    pub warehouse_id: i64,
    pub kpi: String,
    /// Both empty removes the warehouse's target
    #[serde(default)]
    pub target: Option<f64>,
    #[serde(default)]
    pub warning: Option<f64>,
}

// ------------------------------------------------------------------------------ calculation

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grain {
    Day,
    Week,
    Month,
}

impl Grain {
    pub fn parse(s: &str) -> FlowResult<Grain> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "day" => Ok(Grain::Day),
            "week" => Ok(Grain::Week),
            "month" => Ok(Grain::Month),
            other => Err(FlowError::Invalid(format!("grain must be day, week or month: {other}"))),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Grain::Day => "day",
            Grain::Week => "week",
            Grain::Month => "month",
        }
    }

    fn bucket(self, day: NaiveDate) -> NaiveDate {
        match self {
            Grain::Day => day,
            Grain::Week => day - Duration::days(day.weekday().num_days_from_monday() as i64),
            Grain::Month => day.with_day(1).unwrap(),
        }
    }

    fn next(self, bucket: NaiveDate) -> NaiveDate {
        match self {
            Grain::Day => bucket + Duration::days(1),
            Grain::Week => bucket + Duration::days(7),
            Grain::Month => bucket.checked_add_months(Months::new(1)).unwrap(),
        }
    }
}

/// Refuses a range that ends before it starts or spans more than 13 months.
pub fn check_range(from: NaiveDate, to: NaiveDate) -> FlowResult<()> {
    if to < from {
        return Err(FlowError::Invalid("to must be on or after from".to_string()));
    }
    if from.checked_add_months(Months::new(13)).is_none_or(|limit| to >= limit) {
        return Err(FlowError::Invalid("A KPI range is at most 13 months".to_string()));
    }
    Ok(())
}

/// The records of one KPI whose local day is in `from..=to`.
async fn records(app: &AppState, conn: &mut SqliteConnection, d: &Def, warehouse_id: i64, from: NaiveDate, to: NaiveDate) -> FlowResult<Vec<(NaiveDate, KpiRecord)>> {
    let tz = warehouse_tz(app, warehouse_id);
    let (start, end) = if d.date_only {
        (from.to_string(), to.to_string())
    } else {
        (db_time(local_to_utc(tz, from.and_hms_opt(0, 0, 0).unwrap())), db_time(local_to_utc(tz, (to + Duration::days(1)).and_hms_opt(0, 0, 0).unwrap())))
    };
    let grace = app.get_setting_as_i64_or_default(warehouse_id, "appointment_grace_min", 15).max(0);
    let sql = d.sql.replace("{SHIPPED}", SHIPPED_ORDERS).replace("{FIRST}", FIRST_SHIPMENTS).replace("{GRACE}", &grace.to_string());
    let rows: Vec<KpiRecord> = query_as(sqlx::AssertSqlSafe(sql)).bind(&start).bind(&end).bind(warehouse_id).fetch_all(&mut *conn).await?;
    let mut out = Vec::with_capacity(rows.len());
    for mut r in rows {
        let day = if d.date_only {
            match NaiveDate::parse_from_str(r.at.get(..10).unwrap_or(""), "%Y-%m-%d") {
                Ok(day) => day,
                Err(_) => continue,
            }
        } else {
            match NaiveDateTime::parse_from_str(&r.at, "%Y-%m-%d %H:%M:%S") {
                Ok(t) => DateTime::<Utc>::from_naive_utc_and_offset(t, Utc).with_timezone(&tz).date_naive(),
                Err(_) => continue,
            }
        };
        if day < from || day > to {
            continue;
        }
        if d.by_due {
            let due = r.due.as_deref().and_then(|s| NaiveDate::parse_from_str(s.get(..10).unwrap_or(""), "%Y-%m-%d").ok());
            r.numerator = if due.is_some_and(|due| day <= due) { 1.0 } else { 0.0 };
        }
        out.push((day, r));
    }
    Ok(out)
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn point(d: &Def, bucket: NaiveDate, recs: &[&KpiRecord]) -> KpiPoint {
    let numerator: f64 = recs.iter().map(|r| r.numerator).sum();
    let denominator: f64 = recs.iter().map(|r| r.denominator).sum();
    let value = match d.agg {
        Agg::Ratio if denominator > 0.0 => Some(numerator / denominator * if d.unit == "percent" { 100.0 } else { 1.0 }),
        Agg::Median if !recs.is_empty() => {
            let mut v: Vec<f64> = recs.iter().map(|r| r.numerator).collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let n = v.len();
            Some(if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 })
        }
        _ => None,
    };
    KpiPoint { bucket, value: value.map(round2), numerator: round2(numerator), denominator: round2(denominator), count: recs.len() as i64 }
}

/// good, warning or bad against the target (the warning level, else the target, is the line).
pub fn status(d: &Def, value: Option<f64>, target: Option<f64>, warning: Option<f64>) -> Option<String> {
    let (value, target) = (value?, target?);
    let worse = |v: f64, line: f64| if d.higher_is_better { v < line } else { v > line };
    Some(
        if !worse(value, target) {
            "good"
        } else if warning.is_some_and(|w| !worse(value, w)) {
            "warning"
        } else {
            "bad"
        }
        .to_string(),
    )
}

/// The targets in force for a warehouse: its own, else the default (warehouse 0).
pub async fn targets(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<KpiTarget>> {
    let rows: Vec<(i64, String, Option<f64>, Option<f64>)> =
        query_as("SELECT warehouse_id, kpi, target, warning FROM kpi_targets WHERE warehouse_id IN (0, ?) ORDER BY warehouse_id").bind(warehouse_id).fetch_all(&mut *conn).await?;
    let mut set: HashMap<String, (i64, Option<f64>, Option<f64>)> = HashMap::new();
    for (wh, kpi, target, warning) in rows {
        // The warehouse's own row comes last and wins.
        set.insert(kpi, (wh, target, warning));
    }
    Ok(DEFS
        .iter()
        .map(|d| {
            let found = set.get(d.id);
            KpiTarget {
                kpi: d.id.to_string(),
                name: d.name.to_string(),
                unit: d.unit.to_string(),
                higher_is_better: d.higher_is_better,
                target: found.and_then(|f| f.1),
                warning: found.and_then(|f| f.2),
                set_for: found.map(|f| f.0),
            }
        })
        .collect())
}

pub async fn save_target(conn: &mut SqliteConnection, dto: &KpiTargetDto, user_id: i64) -> FlowResult<()> {
    def(&dto.kpi)?;
    if dto.warehouse_id < 0 {
        return Err(FlowError::Invalid("warehouseId must be 0 or a warehouse".to_string()));
    }
    if dto.target.is_none() && dto.warning.is_none() {
        query("DELETE FROM kpi_targets WHERE warehouse_id = ? AND kpi = ?").bind(dto.warehouse_id).bind(&dto.kpi).execute(&mut *conn).await?;
    } else {
        if dto.target.is_none() {
            return Err(FlowError::Invalid("A warning level needs a target".to_string()));
        }
        query(
            "INSERT INTO kpi_targets (warehouse_id, kpi, target, warning, updated_by) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(warehouse_id, kpi) DO UPDATE SET target = excluded.target, warning = excluded.warning,
                 updated_by = excluded.updated_by, updated_at = CURRENT_TIMESTAMP",
        )
        .bind(dto.warehouse_id)
        .bind(&dto.kpi)
        .bind(dto.target)
        .bind(dto.warning)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    }
    clear_cache();
    Ok(())
}

fn cache() -> &'static Mutex<HashMap<String, (Instant, KpiReport)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, KpiReport)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Forgets every cached answer (after a target changes).
pub fn clear_cache() {
    if let Ok(mut c) = cache().lock() {
        c.clear();
    }
}

/// Every KPI (or only `only`) for a warehouse (0 = all) over `from..=to` by `grain`.
pub async fn report(app: &AppState, conn: &mut SqliteConnection, warehouse_id: i64, from: NaiveDate, to: NaiveDate, grain: Grain, only: Option<&str>) -> FlowResult<KpiReport> {
    check_range(from, to)?;
    let seconds = app.get_setting_as_i64_or_default(0, "kpi_cache_seconds", 60).max(0) as u64;
    let key = format!("{}|{warehouse_id}|{from}|{to}|{}|{}", app.tenant, grain.name(), only.unwrap_or(""));
    if seconds > 0 {
        if let Some((at, found)) = cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
            if at.elapsed().as_secs() < seconds {
                return Ok(found);
            }
        }
    }
    let targets = targets(conn, warehouse_id).await?;
    let mut kpis = Vec::new();
    for d in DEFS.iter().filter(|d| only.is_none_or(|o| o == d.id)) {
        let recs = records(app, conn, d, warehouse_id, from, to).await?;
        let mut by_bucket: BTreeMap<NaiveDate, Vec<&KpiRecord>> = BTreeMap::new();
        for (day, r) in &recs {
            by_bucket.entry(grain.bucket(*day)).or_default().push(r);
        }
        let mut points = Vec::new();
        let mut bucket = grain.bucket(from);
        while bucket <= to {
            points.push(point(d, bucket, by_bucket.get(&bucket).map(Vec::as_slice).unwrap_or(&[])));
            bucket = grain.next(bucket);
        }
        let all: Vec<&KpiRecord> = recs.iter().map(|(_, r)| r).collect();
        let total = point(d, from, &all);
        let t = targets.iter().find(|t| t.kpi == d.id);
        let (target, warning) = (t.and_then(|t| t.target), t.and_then(|t| t.warning));
        kpis.push(KpiSeries {
            kpi: d.id.to_string(),
            name: d.name.to_string(),
            unit: d.unit.to_string(),
            higher_is_better: d.higher_is_better,
            status: status(d, total.value, target, warning),
            target,
            warning,
            total,
            points,
        });
    }
    let found = KpiReport { warehouse_id, from, to, grain: grain.name().to_string(), time_zone: warehouse_tz(app, warehouse_id).name().to_string(), kpis };
    if seconds > 0 {
        if let Ok(mut c) = cache().lock() {
            if c.len() > 500 {
                c.clear();
            }
            c.insert(key, (Instant::now(), found.clone()));
        }
    }
    Ok(found)
}

/// The records behind one KPI on one local day.
pub async fn drill(app: &AppState, conn: &mut SqliteConnection, kpi: &str, warehouse_id: i64, day: NaiveDate) -> FlowResult<KpiDrill> {
    let d = def(kpi)?;
    let recs = records(app, conn, d, warehouse_id, day, day).await?;
    let refs: Vec<&KpiRecord> = recs.iter().map(|(_, r)| r).collect();
    let point = point(d, day, &refs);
    Ok(KpiDrill { kpi: d.into(), day, point, records: recs.into_iter().map(|(_, r)| r).collect() })
}

/// The warehouse's local today.
pub fn today(app: &AppState, warehouse_id: i64) -> NaiveDate {
    Utc::now().with_timezone(&warehouse_tz(app, warehouse_id)).date_naive()
}

// ------------------------------------------------------------------------------ targets check

/// Exception 34's reference: the day and the KPI, so it is raised once per KPI and day.
pub fn exception_ref(day: NaiveDate, d: &Def) -> i64 {
    (day.year() as i64 * 10_000 + day.month() as i64 * 100 + day.day() as i64) * 100 + d.index
}

/// Raises exception 34 for each KPI with a target that was worse than its warning level (else its
/// target) on `day` in the warehouse. Returns how many were raised.
pub async fn check_day(app: &AppState, warehouse_id: i64, day: NaiveDate) -> FlowResult<i64> {
    let mut conn = app.pool.acquire().await?;
    let targets = targets(&mut conn, warehouse_id).await?;
    if targets.iter().all(|t| t.target.is_none()) {
        return Ok(0);
    }
    let mut raised = 0;
    for t in targets.iter().filter(|t| t.target.is_some()) {
        let d = def(&t.kpi)?;
        let recs = records(app, &mut conn, d, warehouse_id, day, day).await?;
        let refs: Vec<&KpiRecord> = recs.iter().map(|(_, r)| r).collect();
        let p = point(d, day, &refs);
        let Some(value) = p.value else { continue };
        let line = t.warning.or(t.target).unwrap();
        let worse = if d.higher_is_better { value < line } else { value > line };
        if !worse {
            continue;
        }
        let unit = match d.unit {
            "percent" => "%",
            "hours" => " h",
            _ => " an hour",
        };
        let ex = crate::exceptions::ExceptionDto::new(
            format!("{} was {value}{unit} on {day}, worse than {line}{unit} (target {}{unit})", d.name, t.target.unwrap()),
            warehouse_id,
            crate::exceptions::ExceptionLevel::Warning,
            crate::exceptions::ExceptionCode::KpiBelowTarget,
            exception_ref(day, d),
        );
        if crate::exceptions::add_unique_exception(ex, app).await? {
            raised += 1;
        }
    }
    Ok(raised)
}

/// Once a day per warehouse, after its local day ends: checks the day just ended. `job_runs`
/// keeps the last day checked (job `KPI_TARGETS:{warehouse}`), so a restart doesn't check twice.
pub async fn check_targets(app: &AppState) -> FlowResult<i64> {
    let warehouses: Vec<i64> = sqlx::query_scalar("SELECT id FROM warehouses WHERE active").fetch_all(&app.pool).await?;
    let mut raised = 0;
    for wh in warehouses {
        let yesterday = today(app, wh) - Duration::days(1);
        let claimed = query(
            "INSERT INTO job_runs (job, last_run_on) VALUES (?, ?)
             ON CONFLICT(job) DO UPDATE SET last_run_on = excluded.last_run_on, last_run_at = CURRENT_TIMESTAMP
             WHERE job_runs.last_run_on < excluded.last_run_on",
        )
        .bind(format!("KPI_TARGETS:{wh}"))
        .bind(yesterday.to_string())
        .execute(&app.pool)
        .await?
        .rows_affected()
            == 1;
        if claimed {
            raised += check_day(app, wh, yesterday).await?;
        }
    }
    Ok(raised)
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn buckets_and_ranges() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(); // a Wednesday
        assert_eq!(Grain::Week.bucket(d), NaiveDate::from_ymd_opt(2026, 12, 21).unwrap());
        assert_eq!(Grain::Month.bucket(d), NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        assert_eq!(Grain::Month.next(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()), NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert!(check_range(d, d).is_ok());
        assert!(check_range(d, d - Duration::days(1)).is_err());
        assert!(check_range(NaiveDate::from_ymd_opt(2025, 11, 24).unwrap(), d).is_ok());
        assert!(check_range(NaiveDate::from_ymd_opt(2025, 11, 23).unwrap(), d).is_err());
        assert_eq!(DEFS.iter().map(|d| d.index).collect::<Vec<_>>(), (1..=13).collect::<Vec<_>>());
    }

    #[test]
    fn status_follows_direction() {
        let pct = def("on_time_shipment").unwrap();
        assert_eq!(status(pct, Some(96.0), Some(95.0), Some(90.0)).as_deref(), Some("good"));
        assert_eq!(status(pct, Some(92.0), Some(95.0), Some(90.0)).as_deref(), Some("warning"));
        assert_eq!(status(pct, Some(80.0), Some(95.0), Some(90.0)).as_deref(), Some("bad"));
        let hours = def("dock_to_stock").unwrap();
        assert_eq!(status(hours, Some(3.0), Some(4.0), Some(8.0)).as_deref(), Some("good"));
        assert_eq!(status(hours, Some(6.0), Some(4.0), Some(8.0)).as_deref(), Some("warning"));
        assert_eq!(status(hours, Some(9.0), Some(4.0), None).as_deref(), Some("bad"));
        assert_eq!(status(hours, None, Some(4.0), None), None);
    }
}
