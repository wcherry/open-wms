//! The report registry (agent_docs/design.md §22.2, decision D3).
//!
//! Each report is registered here once: its parameters, its columns and the permission it needs.
//! It runs the same function as its own endpoint, and its rows come back as JSON objects keyed by
//! the column keys, so one engine picks columns, sorts and exports any of them (JSON, CSV or
//! XLSX), saved views store a report id with its parameters, and schedules run the views.
//!
//! Date parameters take a date (YYYY-MM-DD) or a relative day that is worked out in the
//! warehouse's time zone when the report runs: `today`, `yesterday`, `today-N`, `week_start`,
//! `month_start`, `last_month_start` or `last_month_end`. A saved view with relative dates is what
//! a schedule sends.

use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate};
use serde::Serialize;
use serde_json::{Map, Value};
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::auth::rbac::{has, Permission};
use crate::common::{AppState, FlowError, FlowResult};

/// What a column holds, so exports format it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Int,
    Number,
    Money,
    /// 0–100
    Percent,
    /// 0–1, shown × 100
    Fraction,
    Date,
    DateTime,
    Bool,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Int => "int",
            Kind::Number => "number",
            Kind::Money => "money",
            Kind::Percent => "percent",
            Kind::Fraction => "fraction",
            Kind::Date => "date",
            Kind::DateTime => "datetime",
            Kind::Bool => "bool",
        }
    }
}

pub struct Col {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
}

const fn c(key: &'static str, label: &'static str, kind: Kind) -> Col {
    Col { key, label, kind }
}

/// date, warehouse, select, bool or text
pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    pub options: &'static [&'static str],
    pub default: &'static str,
    pub required: bool,
}

const fn p(key: &'static str, label: &'static str, kind: &'static str, default: &'static str) -> Param {
    Param { key, label, kind, options: &[], default, required: false }
}

const fn select(key: &'static str, label: &'static str, options: &'static [&'static str]) -> Param {
    Param { key, label, kind: "select", options, default: options[0], required: false }
}

const WAREHOUSE: Param = p("warehouseId", "Warehouse", "warehouse", "0");
const WAREHOUSE_ONE: Param = Param { required: true, ..p("warehouseId", "Warehouse", "warehouse", "1") };
const FROM_30: Param = p("from", "From", "date", "today-29");
const FROM_7: Param = p("from", "From", "date", "today-6");
const TO: Param = p("to", "To", "date", "today");

pub struct Report {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    /// None: anyone signed in
    pub permission: Option<Permission>,
    pub params: &'static [Param],
    pub columns: &'static [Col],
}

use Kind::*;

pub const REPORTS: [Report; 15] = [
    Report {
        id: "inventory_valuation",
        name: "Inventory valuation",
        description: "Stock on hand and its value under each warehouse's costing method",
        category: "Inventory",
        permission: Some(Permission::ViewFinancials),
        params: &[WAREHOUSE, Param { options: &["false", "true"], ..p("byLot", "By lot", "bool", "false") }],
        columns: &[c("warehouse", "Warehouse", Text), c("sku", "SKU", Text), c("name", "Item", Text), c("lotId", "Lot", Int), c("method", "Method", Text),
            c("qty", "Quantity", Int), c("unitCost", "Unit cost", Money), c("value", "Value", Money)],
    },
    Report {
        id: "inventory_transactions",
        name: "Inventory ledger",
        description: "Every stock movement, with what it was for (up to 50,000 rows)",
        category: "Inventory",
        permission: Some(Permission::ViewFinancials),
        params: &[WAREHOUSE, FROM_7, TO, p("sku", "SKU", "text", ""), p("type", "Type", "text", "")],
        columns: &[c("createdAt", "When", DateTime), c("txnType", "Type", Text), c("sku", "SKU", Text), c("lotId", "Lot", Int), c("qty", "Quantity", Int),
            c("qtyDelta", "On-hand change", Int), c("fromStorageName", "From", Text), c("toStorageName", "To", Text), c("fromStatus", "From status", Text),
            c("toStatus", "To status", Text), c("reasonCode", "Reason", Text), c("refType", "Ref type", Text), c("refId", "Ref", Int),
            c("unitCost", "Unit cost", Money), c("extendedCost", "Extended cost", Money), c("createdByName", "By", Text), c("note", "Note", Text)],
    },
    Report {
        id: "adjustments",
        name: "Adjustments",
        description: "Approved adjustments by reason, item and user",
        category: "Inventory",
        permission: Some(Permission::ViewFinancials),
        params: &[WAREHOUSE, FROM_30, TO],
        columns: &[c("reasonCode", "Reason", Text), c("sku", "SKU", Text), c("itemName", "Item", Text), c("userName", "User", Text), c("adjustments", "Adjustments", Int),
            c("unitsIn", "Units in", Int), c("unitsOut", "Units out", Int), c("netUnits", "Net units", Int), c("netValue", "Net value", Money)],
    },
    Report {
        id: "cost_of_goods_shipped",
        name: "Cost of goods shipped",
        description: "Units shipped and returned, at cost, by item",
        category: "Finance",
        permission: Some(Permission::ViewFinancials),
        params: &[WAREHOUSE, Param { default: "month_start", ..FROM_30 }, TO],
        columns: &[c("warehouse", "Warehouse", Text), c("sku", "SKU", Text), c("name", "Item", Text), c("qty", "Shipped", Int), c("cost", "Cost", Money),
            c("qtyWithoutCost", "Shipped without cost", Int), c("qtyReturned", "Returned", Int), c("returnedCost", "Returned cost", Money)],
    },
    Report {
        id: "returns",
        name: "Returns",
        description: "Units and value returned, by reason, disposition, customer or SKU",
        category: "Returns",
        permission: Some(Permission::ViewFinancials),
        params: &[WAREHOUSE, FROM_30, TO, select("groupBy", "Group by", &["reason", "disposition", "customer", "sku"])],
        columns: &[c("key", "Key", Text), c("label", "Group", Text), c("units", "Units", Int), c("value", "Value", Money), c("shipped", "Shipped", Int),
            c("returnRate", "Return rate", Fraction)],
    },
    Report {
        id: "vendor_returns",
        name: "Vendor returns",
        description: "Stock sent back to vendors and the credit received, by vendor and reason",
        category: "Returns",
        permission: Some(Permission::ViewFinancials),
        params: &[WAREHOUSE, FROM_30, TO],
        columns: &[c("vendorName", "Vendor", Text), c("reason", "Reason", Text), c("returns", "Returns", Int), c("units", "Units", Int),
            c("valueShipped", "Value shipped", Money), c("creditReceived", "Credit received", Money)],
    },
    Report {
        id: "vendor_accuracy",
        name: "Vendor receipt accuracy",
        description: "How closely each vendor's shipments matched their ASNs, by month",
        category: "Receiving",
        permission: None,
        params: &[WAREHOUSE, Param { default: "today-89", ..FROM_30 }, TO],
        columns: &[c("vendorName", "Vendor", Text), c("month", "Month", Text), c("shipments", "Shipments", Int), c("shipmentsAsExpected", "As expected", Int),
            c("lines", "Lines", Int), c("linesAsExpected", "Lines as expected", Int), c("lineAccuracyPct", "Line accuracy", Percent),
            c("unitsExpected", "Units expected", Int), c("unitsReceived", "Units received", Int), c("unitsShort", "Short", Int), c("unitsOver", "Over", Int),
            c("unitsDamaged", "Damaged", Int), c("unitsExtra", "Extra", Int)],
    },
    Report {
        id: "appointments_on_time",
        name: "Appointment on-time",
        description: "Dock appointments early, on time, late and no-show",
        category: "Dock and yard",
        permission: Some(Permission::ManageOperations),
        params: &[WAREHOUSE, Param { default: "today-27", ..FROM_30 }, TO, select("groupBy", "Group by", &["carrier", "vendor", "week"])],
        columns: &[c("label", "Group", Text), c("appointments", "Appointments", Int), c("early", "Early", Int), c("onTime", "On time", Int), c("late", "Late", Int),
            c("noShow", "No-show", Int), c("onTimePct", "On time", Percent)],
    },
    Report {
        id: "dock_utilization",
        name: "Dock utilization",
        description: "Hours booked against hours open, by dock and day",
        category: "Dock and yard",
        permission: Some(Permission::ManageOperations),
        params: &[WAREHOUSE, FROM_7, TO],
        columns: &[c("dockName", "Dock", Text), c("date", "Date", Date), c("openHours", "Open hours", Number), c("bookedHours", "Booked hours", Number),
            c("utilization", "Utilization", Percent)],
    },
    Report {
        id: "yard_dwell",
        name: "Yard dwell",
        description: "Trailer dwell and detention by carrier and month",
        category: "Dock and yard",
        permission: Some(Permission::ManageOperations),
        params: &[WAREHOUSE_ONE, Param { default: "today-89", ..FROM_30 }, TO],
        columns: &[c("carrierName", "Carrier", Text), c("month", "Month", Text), c("trailers", "Trailers", Int), c("onSite", "On site", Int),
            c("avgDwellHours", "Average dwell (h)", Number), c("maxDwellHours", "Longest dwell (h)", Number), c("detained", "Detained", Int),
            c("detentionHours", "Detention hours", Number)],
    },
    Report {
        id: "labor_performance",
        name: "Labor performance",
        description: "Tasks, units, earned and direct hours, performance and utilization",
        category: "Labor",
        permission: Some(Permission::ManageWorkforce),
        params: &[WAREHOUSE, FROM_7, TO, select("groupBy", "Group by", &["worker", "team", "kind", "day"])],
        columns: &[c("label", "Group", Text), c("tasks", "Tasks", Int), c("units", "Units", Int), c("lines", "Lines", Int), c("shorts", "Shorts", Int),
            c("refusedScans", "Refused scans", Int), c("earnedHours", "Earned hours", Number), c("directHours", "Direct hours", Number),
            c("clockedHours", "Clocked hours", Number), c("performance", "Performance", Percent), c("utilization", "Utilization", Percent),
            c("unitsPerHour", "Units an hour", Number), c("linesPerHour", "Lines an hour", Number)],
    },
    Report {
        id: "timesheets",
        name: "Timesheets",
        description: "Clock-in and clock-out punches by worker and day",
        category: "Labor",
        permission: Some(Permission::ManageWorkforce),
        params: &[FROM_7, TO],
        columns: &[c("date", "Date", Date), c("username", "Username", Text), c("fullName", "Name", Text), c("clockInTime", "Clock in", Text),
            c("clockOutTime", "Clock out", Text), c("timeWorked", "Minutes worked", Int)],
    },
    Report {
        id: "velocity",
        name: "Item velocity (ABC)",
        description: "Each item's pick lines, units and ABC class from the last velocity run",
        category: "Inventory",
        permission: None,
        params: &[WAREHOUSE_ONE, p("class", "Class", "text", "")],
        columns: &[c("rank", "Rank", Int), c("sku", "SKU", Text), c("itemName", "Item", Text), c("abcClass", "Class", Text), c("computedClass", "Computed class", Text),
            c("classLocked", "Locked", Bool), c("pickLines", "Pick lines", Int), c("units", "Units", Int), c("orders", "Orders", Int),
            c("avgDailyUnits", "Units a day", Number), c("value", "Value", Money)],
    },
    Report {
        id: "space_utilization",
        name: "Space utilization",
        description: "Positions, cube and weight used now, by region, type or warehouse",
        category: "Inventory",
        permission: None,
        params: &[WAREHOUSE_ONE, select("groupBy", "Group by", &["region", "type", "warehouse"])],
        columns: &[c("key", "Group", Text), c("locations", "Locations", Int), c("locationsEmpty", "Empty", Int), c("positionsCapacity", "Positions", Int),
            c("positionsUsed", "Positions used", Int), c("positionsPct", "Positions used", Percent), c("cubeCapacity", "Cube", Number),
            c("cubeUsed", "Cube used", Number), c("cubePct", "Cube used", Percent), c("weightUsed", "Weight", Number)],
    },
    Report {
        id: "kpis",
        name: "KPIs by day",
        description: "Each standard KPI's value, numerator and denominator, by day, week or month",
        category: "KPIs",
        permission: None,
        params: &[WAREHOUSE, FROM_7, TO, select("grain", "Grain", &["day", "week", "month"])],
        columns: &[c("bucket", "From", Date), c("kpi", "KPI", Text), c("name", "Name", Text), c("value", "Value", Number), c("unit", "Unit", Text),
            c("numerator", "Numerator", Number), c("denominator", "Denominator", Number), c("count", "Records", Int), c("target", "Target", Number)],
    },
];

pub fn find(id: &str) -> FlowResult<&'static Report> {
    REPORTS.iter().find(|r| r.id == id).ok_or_else(|| FlowError::NotFound(format!("Report {id}")))
}

pub fn may_run(user: &AuthenticatedUser, r: &Report) -> bool {
    r.permission.is_none_or(|perm| has(user, perm))
}

// ------------------------------------------------------------------------------ shapes

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportColumn {
    pub key: String,
    pub label: String,
    /// text, int, number, money, percent (0–100), fraction (0–1), date, datetime or bool
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportParam {
    pub key: String,
    pub label: String,
    /// date, warehouse, select, bool or text
    pub kind: String,
    pub options: Vec<String>,
    /// A date, or a relative day such as today-29 or month_start
    pub default: String,
    pub required: bool,
}

/// A registered report, as the report library lists it.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    /// The permission it needs (None: anyone signed in)
    pub permission: Option<Permission>,
    pub params: Vec<ReportParam>,
    pub columns: Vec<ReportColumn>,
}

impl From<&Report> for ReportInfo {
    fn from(r: &Report) -> Self {
        ReportInfo {
            id: r.id.to_string(),
            name: r.name.to_string(),
            description: r.description.to_string(),
            category: r.category.to_string(),
            permission: r.permission,
            params: r
                .params
                .iter()
                .map(|p| ReportParam {
                    key: p.key.to_string(),
                    label: p.label.to_string(),
                    kind: p.kind.to_string(),
                    options: p.options.iter().map(|o| o.to_string()).collect(),
                    default: p.default.to_string(),
                    required: p.required,
                })
                .collect(),
            columns: r.columns.iter().map(|c| ReportColumn { key: c.key.to_string(), label: c.label.to_string(), kind: c.kind.name().to_string() }).collect(),
        }
    }
}

/// A report's rows (`GET /reports/{id}/run`).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReportResult {
    pub report: String,
    pub name: String,
    /// The parameters it ran with, relative days worked out
    pub params: HashMap<String, String>,
    /// The columns shown, in order
    pub columns: Vec<ReportColumn>,
    /// Objects keyed by the column keys
    #[schema(value_type = Vec<Object>)]
    pub rows: Vec<Map<String, Value>>,
    pub total: usize,
}

// ------------------------------------------------------------------------------ running

/// A date parameter's value: a date, or a relative day in the time zone's today.
pub fn resolve_date(value: &str, today: NaiveDate) -> FlowResult<NaiveDate> {
    let v = value.trim().to_ascii_lowercase();
    let first = today.with_day(1).unwrap();
    let day = match v.as_str() {
        "today" => Some(today),
        "yesterday" => Some(today - Duration::days(1)),
        "week_start" => Some(today - Duration::days(today.weekday().num_days_from_monday() as i64)),
        "month_start" => Some(first),
        "last_month_end" => Some(first - Duration::days(1)),
        "last_month_start" => (first - Duration::days(1)).with_day(1),
        _ => match v.strip_prefix("today-").map(|n| n.parse::<i64>()) {
            Some(Ok(n)) if (0..=3660).contains(&n) => Some(today - Duration::days(n)),
            _ => NaiveDate::parse_from_str(&v, "%Y-%m-%d").ok(),
        },
    };
    day.ok_or_else(|| FlowError::Invalid(format!("Not a date or relative day (today, yesterday, today-N, week_start, month_start, last_month_start, last_month_end): {value}")))
}

/// The parameters to run with: the given ones over the defaults, relative days resolved,
/// selects checked. Unknown parameters are refused.
pub fn resolve_params(app: &AppState, r: &Report, given: &HashMap<String, String>) -> FlowResult<HashMap<String, String>> {
    for key in given.keys() {
        if !r.params.iter().any(|p| p.key == key) && !["format", "columns", "sort", "desc"].contains(&key.as_str()) {
            return Err(FlowError::Invalid(format!("{} has no parameter {key}", r.id)));
        }
    }
    let mut out = HashMap::new();
    let raw = |p: &Param| given.get(p.key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| p.default.to_string());
    let warehouse_id: i64 = r.params.iter().find(|p| p.kind == "warehouse").map(raw).unwrap_or_default().parse().unwrap_or(0);
    let today = crate::kpis::service::today(app, warehouse_id);
    for p in r.params {
        let v = raw(p);
        let v = match p.kind {
            "date" => resolve_date(&v, today)?.to_string(),
            "warehouse" => v.parse::<i64>().map_err(|_| FlowError::Invalid(format!("{} must be a number", p.key)))?.to_string(),
            "bool" if v != "true" && v != "false" => return Err(FlowError::Invalid(format!("{} must be true or false", p.key))),
            "select" if !p.options.contains(&v.to_ascii_lowercase().as_str()) => {
                return Err(FlowError::Invalid(format!("{} must be one of {}", p.key, p.options.join(", "))));
            }
            "select" => v.to_ascii_lowercase(),
            _ => v,
        };
        if p.required && v.is_empty() {
            return Err(FlowError::Invalid(format!("{} is required", p.key)));
        }
        out.insert(p.key.to_string(), v);
    }
    if let (Some(from), Some(to)) = (out.get("from"), out.get("to")) {
        if to < from {
            return Err(FlowError::Invalid("to must be on or after from".to_string()));
        }
    }
    Ok(out)
}

fn objects(v: Value) -> Vec<Map<String, Value>> {
    match v {
        Value::Array(items) => items.into_iter().filter_map(|i| if let Value::Object(m) = i { Some(m) } else { None }).collect(),
        _ => Vec::new(),
    }
}

fn json<T: Serialize>(v: &T) -> FlowResult<Value> {
    serde_json::to_value(v).map_err(|e| FlowError::Invalid(e.to_string()))
}

fn date(params: &HashMap<String, String>, key: &str) -> NaiveDate {
    params.get(key).and_then(|v| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok()).unwrap_or_default()
}

/// A report's rows as objects, for the resolved parameters. `user` decides what it may see (the
/// velocity report shows value only with ViewFinancials).
pub async fn rows(app: &AppState, user: &AuthenticatedUser, r: &Report, params: &HashMap<String, String>) -> FlowResult<Vec<Map<String, Value>>> {
    let wh: i64 = params.get("warehouseId").and_then(|v| v.parse().ok()).unwrap_or(0);
    let (from, to) = (date(params, "from"), date(params, "to"));
    let text = |k: &str| params.get(k).cloned().unwrap_or_default();
    let range_year = || -> FlowResult<()> {
        if (to - from).num_days() > 366 {
            return Err(FlowError::Invalid("A range of at most a year".to_string()));
        }
        Ok(())
    };
    let mut conn = app.pool.acquire().await?;
    let with_total = |mut rows: Vec<Map<String, Value>>, total: Value, label_key: &str| {
        if let Value::Object(mut t) = total {
            t.insert(label_key.to_string(), Value::String("Total".to_string()));
            rows.push(t);
        }
        rows
    };
    Ok(match r.id {
        "inventory_valuation" => objects(json(&super::inventory_valuation(wh, text("byLot") == "true", &app.pool).await?.rows)?),
        "inventory_transactions" => {
            range_year()?;
            let filter = crate::inventory::ledger::TransactionFilter {
                warehouse_id: wh,
                sku: Some(text("sku")).filter(|s| !s.is_empty()),
                lot_id: None,
                txn_type: Some(text("type").to_uppercase()).filter(|s| !s.is_empty()),
                from: Some(from.to_string()),
                to: Some(to.to_string()),
            };
            let (rows, _) = crate::inventory::ledger::find_transactions(&app.pool, &filter, 1, 50_000).await?;
            objects(json(&rows)?)
        }
        "adjustments" => objects(json(&crate::adjustments::service::report(&mut conn, wh, &from.to_string(), &to.to_string()).await?)?),
        "cost_of_goods_shipped" => objects(json(&super::cost_of_goods_shipped(wh, from, to, &app.pool).await?.rows)?),
        "returns" => {
            range_year()?;
            objects(json(&crate::returns::disposition::report(&mut conn, wh, &from.to_string(), &to.to_string(), &text("groupBy")).await?)?)
        }
        "vendor_returns" => {
            range_year()?;
            objects(json(&crate::returns::vendor::report(&mut conn, wh, &from.to_string(), &to.to_string()).await?.rows)?)
        }
        "vendor_accuracy" => {
            let w = (wh > 0).then_some(wh);
            objects(json(&crate::receipts::service::vendor_accuracy(&mut conn, w, Some(&from.to_string()), Some(&to.to_string())).await?)?)
        }
        "appointments_on_time" => {
            let rep = crate::appointments::service::on_time(&mut conn, app, wh, from, to, &text("groupBy")).await?;
            with_total(objects(json(&rep.rows)?), json(&rep.total)?, "label")
        }
        "dock_utilization" => objects(json(&crate::appointments::service::dock_utilization(&mut conn, app, wh, from, to).await?)?),
        "yard_dwell" => objects(json(&crate::yard::service::dwell_report(&mut conn, wh, from, to, crate::common::warehouse_tz(app, wh)).await?)?),
        "labor_performance" => {
            let q = crate::labor::service::PerformanceQuery {
                warehouse_id: wh,
                from,
                to,
                group_by: crate::labor::service::GroupBy::parse(&text("groupBy"))?,
                user_id: None,
            };
            let rep = crate::labor::service::performance(&mut conn, &q).await?;
            let mut rows = with_total(objects(json(&rep.rows)?), json(&rep.total)?, "label");
            for row in &mut rows {
                for (secs, hours) in [("earnedSeconds", "earnedHours"), ("directSeconds", "directHours"), ("clockedSeconds", "clockedHours")] {
                    let h = row.get(secs).and_then(Value::as_f64).map(|s| ((s / 36.0).round() / 100.0).into()).unwrap_or(Value::Null);
                    row.insert(hours.to_string(), h);
                }
            }
            rows
        }
        "timesheets" => {
            range_year()?;
            let punches = crate::workers::find_timeclocks(None, from, to + Duration::days(1), true, &app.pool).await?;
            let mut rows = objects(json(&punches)?);
            for row in &mut rows {
                if let Some(Value::String(d)) = row.get("date") {
                    let day = d.get(..10).unwrap_or("").to_string();
                    row.insert("date".to_string(), Value::String(day));
                }
            }
            rows
        }
        "velocity" => {
            let class = Some(text("class").to_ascii_uppercase()).filter(|c| !c.is_empty());
            let page = crate::velocity::service::list(&mut conn, wh, class.as_deref(), None, 0, has(user, Permission::ViewFinancials)).await?;
            objects(json(&page.rows)?)
        }
        "space_utilization" => {
            let u = crate::space::service::utilization(&mut conn, app, wh, &text("groupBy")).await?;
            with_total(objects(json(&u.groups)?), json(&u.total)?, "key")
        }
        "kpis" => {
            let grain = crate::kpis::service::Grain::parse(&text("grain"))?;
            let rep = crate::kpis::service::report(app, &mut conn, wh, from, to, grain, None).await?;
            let mut rows = Vec::new();
            for k in &rep.kpis {
                for pt in &k.points {
                    let mut m = Map::new();
                    m.insert("bucket".into(), pt.bucket.to_string().into());
                    m.insert("kpi".into(), k.kpi.clone().into());
                    m.insert("name".into(), k.name.clone().into());
                    m.insert("value".into(), pt.value.map(Value::from).unwrap_or(Value::Null));
                    m.insert("unit".into(), k.unit.clone().into());
                    m.insert("numerator".into(), pt.numerator.into());
                    m.insert("denominator".into(), pt.denominator.into());
                    m.insert("count".into(), pt.count.into());
                    m.insert("target".into(), k.target.map(Value::from).unwrap_or(Value::Null));
                    rows.push(m);
                }
            }
            rows
        }
        other => return Err(FlowError::NotFound(format!("Report {other}"))),
    })
}

/// The columns to show: the chosen keys in their order (none = every column).
pub fn pick_columns(r: &Report, chosen: &[String]) -> FlowResult<Vec<&'static Col>> {
    if chosen.is_empty() {
        return Ok(r.columns.iter().collect());
    }
    chosen
        .iter()
        .map(|k| r.columns.iter().find(|c| c.key == k).ok_or_else(|| FlowError::Invalid(format!("{} has no column {k}", r.id))))
        .collect()
}

fn compare(a: Option<&Value>, b: Option<&Value>) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    match (a.filter(|v| !v.is_null()), b.filter(|v| !v.is_null())) {
        (None, None) => Equal,
        // Empty values last
        (None, Some(_)) => Greater,
        (Some(_), None) => Less,
        (Some(x), Some(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Equal),
            _ => x.to_string().to_lowercase().cmp(&y.to_string().to_lowercase()),
        },
    }
}

/// Runs a report: rows, chosen columns (keys only), sorted.
pub async fn run(app: &AppState, user: &AuthenticatedUser, r: &Report, given: &HashMap<String, String>, columns: &[String], sort: Option<&str>, desc: bool) -> FlowResult<ReportResult> {
    let params = resolve_params(app, r, given)?;
    let cols = pick_columns(r, columns)?;
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        if !r.columns.iter().any(|c| c.key == s) {
            return Err(FlowError::Invalid(format!("{} has no column {s}", r.id)));
        }
    }
    let mut rows = rows(app, user, r, &params).await?;
    if let Some(s) = sort.filter(|s| !s.is_empty()) {
        // A Total row stays last.
        let total = rows.last().filter(|row| row.values().any(|v| v == "Total")).cloned();
        if total.is_some() {
            rows.pop();
        }
        rows.sort_by(|a, b| {
            let o = compare(a.get(s), b.get(s));
            if desc && a.get(s).is_some_and(|v| !v.is_null()) && b.get(s).is_some_and(|v| !v.is_null()) { o.reverse() } else { o }
        });
        rows.extend(total);
    }
    let rows: Vec<Map<String, Value>> = rows.into_iter().map(|row| cols.iter().map(|c| (c.key.to_string(), row.get(c.key).cloned().unwrap_or(Value::Null))).collect()).collect();
    Ok(ReportResult {
        report: r.id.to_string(),
        name: r.name.to_string(),
        params,
        columns: cols.iter().map(|c| ReportColumn { key: c.key.to_string(), label: c.label.to_string(), kind: c.kind.name().to_string() }).collect(),
        total: rows.len(),
        rows,
    })
}

// ------------------------------------------------------------------------------ export

fn cell_text(v: &Value, kind: &str) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "Yes" } else { "No" }.to_string(),
        Value::Number(n) => match (kind, n.as_f64()) {
            ("fraction", Some(f)) => format!("{:.1}", f * 100.0),
            ("money", Some(f)) => format!("{f:.2}"),
            ("percent" | "number", Some(f)) if n.is_f64() => format!("{:.2}", f).trim_end_matches('0').trim_end_matches('.').to_string(),
            _ => n.to_string(),
        },
        other => other.to_string(),
    }
}

pub fn to_csv(result: &ReportResult) -> String {
    let mut body = super::csv_row(&result.columns.iter().map(|c| if c.kind == "fraction" || c.kind == "percent" { format!("{} %", c.label) } else { c.label.clone() }).collect::<Vec<_>>());
    for row in &result.rows {
        body.push_str(&super::csv_row(&result.columns.iter().map(|c| cell_text(row.get(&c.key).unwrap_or(&Value::Null), &c.kind)).collect::<Vec<_>>()));
    }
    body
}

pub fn to_xlsx(result: &ReportResult) -> FlowResult<Vec<u8>> {
    use rust_xlsxwriter::{Format, Workbook};
    let err = |e: rust_xlsxwriter::XlsxError| FlowError::Invalid(format!("XLSX: {e}"));
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    let name: String = result.name.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
    sheet.set_name(&name).map_err(err)?;
    let bold = Format::new().set_bold();
    let money = Format::new().set_num_format("#,##0.00");
    let pct = Format::new().set_num_format("0.0");
    for (i, c) in result.columns.iter().enumerate() {
        let label = if c.kind == "fraction" || c.kind == "percent" { format!("{} %", c.label) } else { c.label.clone() };
        sheet.write_string_with_format(0, i as u16, &label, &bold).map_err(err)?;
        sheet.set_column_width(i as u16, (label.len() as f64 + 4.0).max(12.0)).map_err(err)?;
    }
    for (r, row) in result.rows.iter().enumerate() {
        let r = r as u32 + 1;
        for (i, c) in result.columns.iter().enumerate() {
            let col = i as u16;
            match row.get(&c.key).unwrap_or(&Value::Null) {
                Value::Null => {}
                Value::Number(n) => {
                    let f = n.as_f64().unwrap_or_default();
                    match c.kind.as_str() {
                        "money" => sheet.write_number_with_format(r, col, f, &money),
                        "fraction" => sheet.write_number_with_format(r, col, f * 100.0, &pct),
                        "percent" => sheet.write_number_with_format(r, col, f, &pct),
                        _ => sheet.write_number(r, col, f),
                    }
                    .map_err(err)?;
                }
                Value::Bool(b) => {
                    sheet.write_boolean(r, col, *b).map_err(err)?;
                }
                v => {
                    sheet.write_string(r, col, cell_text(v, &c.kind)).map_err(err)?;
                }
            }
        }
    }
    book.save_to_buffer().map_err(err)
}

/// A file name for an export: the report id and its dates.
pub fn file_name(result: &ReportResult, ext: &str) -> String {
    let mut name = result.report.replace('_', "-");
    if let (Some(f), Some(t)) = (result.params.get("from"), result.params.get("to")) {
        name.push_str(&format!("-{f}-to-{t}"));
    }
    format!("{name}.{ext}")
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn relative_days() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(); // a Thursday
        let d = |v: &str| resolve_date(v, today).unwrap().to_string();
        assert_eq!(d("today"), "2026-12-24");
        assert_eq!(d("yesterday"), "2026-12-23");
        assert_eq!(d("today-29"), "2026-11-25");
        assert_eq!(d("week_start"), "2026-12-21");
        assert_eq!(d("month_start"), "2026-12-01");
        assert_eq!((d("last_month_start"), d("last_month_end")), ("2026-11-01".to_string(), "2026-11-30".to_string()));
        assert_eq!(d("2026-01-05"), "2026-01-05");
        assert!(resolve_date("next week", today).is_err());
    }

    #[test]
    fn every_report_is_unique_and_runnable() {
        let mut ids: Vec<&str> = REPORTS.iter().map(|r| r.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), REPORTS.len());
        for r in &REPORTS {
            let mut keys: Vec<&str> = r.columns.iter().map(|c| c.key).collect();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), r.columns.len(), "{}", r.id);
        }
    }
}
