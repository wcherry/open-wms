//! Labor planning (agent_docs/design.md §21.3, Group F's F3): for each shift of the coming days,
//! the hours the known work needs against the hours scheduled.
//!
//! - **Known work**, placed in the shift it falls in: inbound pallets (RECEIVE and PUTAWAY) of
//!   receiving loads by their expected time; the unpicked lines of open orders (PICK), in the
//!   last shift that starts before they are due (a live wave's cutoff, else the requested ship
//!   date); pending counts (COUNT) in the first shift of their day; and live PUTAWAY, MOVE and
//!   REPLENISH tasks in the shift running now. Work already late goes in the first shift.
//! - **Required hours** = the work × the labor standard in use for its kind (§21.2; no walking
//!   counted) ÷ the expected utilization (`labor_plan_utilization`, 85%, or the what-if's).
//! - **Baseline**: the standard hours actually done in the same shift's hours on the same
//!   weekday, averaged over the last four weeks, for work not yet known (orders still to come,
//!   replenishment). Shown beside the known work; the hours needed are the larger of the two.
//! - **Scheduled hours** = the workers assigned to the shift × its length less
//!   `shift_break_minutes`; per kind, how many of them may do it (their task kinds, §21.1).

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::Serialize;
use sqlx::{query_as, FromRow, SqliteConnection};
use utoipa::ToSchema;

use super::service::{standard_for, LaborStandard};
use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{FlowError, FlowResult};
use crate::tasks::floor::{self, kind};

/// One kind of work in a shift.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KindPlan {
    pub kind: String,
    /// Known work: tasks, units and lines
    pub tasks: i64,
    pub units: i64,
    pub lines: i64,
    /// The known work's hours at the expected utilization
    pub required_hours: f64,
    /// What the same shift usually needs (the last four same weekdays)
    pub baseline_hours: f64,
    /// Scheduled workers who may do this kind
    pub able_workers: i64,
}

/// A shift: what it needs against what it has.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShiftPlan {
    /// The shift's id (`shifts.id`)
    pub id: i64,
    pub warehouse_id: i64,
    /// e.g. 2026-12-18-1 (its day, then its number; a night shift starts after midnight)
    pub shift_id: String,
    /// The schedule day the shift belongs to (from its id)
    pub date: NaiveDate,
    /// 1, 2 or 3
    pub number: i64,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    /// Working hours a worker gives the shift: its length less the break
    pub hours_per_worker: f64,
    /// Workers assigned
    pub workers: i64,
    pub scheduled_hours: f64,
    /// Known work
    pub required_hours: f64,
    pub baseline_hours: f64,
    /// The larger of the known work and the baseline
    pub needed_hours: f64,
    /// Scheduled less needed: negative is short
    pub gap_hours: f64,
    /// People the needed hours take
    pub people_needed: i64,
    /// Workers assigned less people needed: negative is short
    pub gap_people: i64,
    pub kinds: Vec<KindPlan>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LaborPlan {
    pub warehouse_id: i64,
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// The utilization the plan assumes, as a percentage
    pub utilization: f64,
    /// What it was over the last four weeks (§21.2), for comparison; none without timed work
    pub historical_utilization: Option<f64>,
    pub break_minutes: i64,
    pub shifts: Vec<ShiftPlan>,
    /// Hours of known work that falls in no shift of the period (no shift scheduled for it)
    pub unplaced_hours: f64,
    pub computed_at: DateTime<Utc>,
}

pub struct PlanQuery {
    /// 0: every warehouse
    pub warehouse_id: i64,
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Percent; none: the warehouse's `labor_plan_utilization`
    pub utilization: Option<f64>,
}

#[derive(FromRow)]
struct ShiftRow {
    id: i64,
    warehouse_id: i64,
    shift_id: String,
    start_time: DateTime<Utc>,
    end_time: DateTime<Utc>,
}

/// A piece of known work: due or expected at `at` (None: now).
struct Work {
    warehouse_id: i64,
    kind: &'static str,
    at: Option<DateTime<Utc>>,
    units: i64,
    lines: i64,
    /// PICK: the last shift starting before `at`; the rest: the shift containing `at`
    before: bool,
}

/// Where a piece of work goes: the index of its shift (shifts sorted by start).
fn place(shifts: &[ShiftRow], w: &Work, now: DateTime<Utc>) -> Option<usize> {
    let mine: Vec<usize> = (0..shifts.len()).filter(|i| shifts[*i].warehouse_id == w.warehouse_id).collect();
    let current = mine.iter().copied().find(|i| shifts[*i].end_time > now);
    let Some(at) = w.at else { return current };
    if at <= now {
        return current;
    }
    if w.before {
        // The last shift that starts before it is due; earlier than every shift: the first
        let last = mine.iter().copied().filter(|i| shifts[*i].start_time < at && shifts[*i].end_time > now).last();
        let beyond = mine.last().is_some_and(|i| at > shifts[*i].end_time + Duration::days(1));
        if beyond {
            return None;
        }
        last.or(current)
    } else {
        mine.iter().copied().find(|i| shifts[*i].start_time <= at && at < shifts[*i].end_time)
    }
}

/// Utilization over the last four weeks in the warehouse, from §21.2's measures.
async fn historical_utilization(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Option<f64>> {
    let today = Utc::now().date_naive();
    let q = super::service::PerformanceQuery { warehouse_id, from: today - Duration::days(28), to: today - Duration::days(1), group_by: super::service::GroupBy::Day, user_id: None };
    Ok(super::service::performance(conn, &q).await?.total.utilization)
}

/// Shift number from its id (`YYYY-MM-DD-N`).
fn shift_number(shift_id: &str) -> i64 {
    shift_id.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(0)
}

pub async fn plan(
    conn: &mut SqliteConnection,
    q: &PlanQuery,
    setting: impl Fn(i64, &str, i64) -> i64,
) -> FlowResult<LaborPlan> {
    if q.to < q.from {
        return Err(FlowError::Invalid("to is before from".to_string()));
    }
    if (q.to - q.from).num_days() > 31 {
        return Err(FlowError::Invalid("Plan a month at most".to_string()));
    }
    if let Some(u) = q.utilization {
        if !(5.0..=100.0).contains(&u) {
            return Err(FlowError::Invalid("utilization is a percentage, 5 to 100".to_string()));
        }
    }
    let now = Utc::now();
    let utilization = q.utilization.unwrap_or_else(|| setting(q.warehouse_id, "labor_plan_utilization", 85) as f64).clamp(5.0, 100.0);
    let break_minutes = setting(q.warehouse_id, "shift_break_minutes", 30).max(0);
    let wh = q.warehouse_id;

    let shifts: Vec<ShiftRow> = query_as(
        "SELECT id, warehouse_id, shift_id, start_time, end_time FROM shifts
         WHERE active AND (? = 0 OR warehouse_id = ?) AND substr(shift_id, 1, 10) BETWEEN ? AND ?
         ORDER BY datetime(start_time), warehouse_id, id",
    )
    .bind(wh)
    .bind(wh)
    .bind(q.from.to_string())
    .bind(q.to.to_string())
    .fetch_all(&mut *conn)
    .await?;
    let range_end = shifts.iter().map(|s| s.end_time).max().unwrap_or(now);

    // ---------------------------------------------------------------- known work
    let mut work: Vec<Work> = Vec::new();
    // Inbound: each pallet still to receive (INCOMING lots) is a RECEIVE and a PUTAWAY
    let inbound: Vec<(i64, Option<DateTime<Utc>>, i64, i64)> = query_as(
        "SELECT l.warehouse_id, l.expected_delivery,
            COALESCE((SELECT SUM(lo.item_qty) FROM lots lo WHERE lo.pallet_id = pa.id AND lo.active), 0),
            COALESCE((SELECT COUNT(*) FROM lots lo WHERE lo.pallet_id = pa.id AND lo.active), 0)
         FROM loads l JOIN pallets pa ON pa.load_id = l.id
         WHERE l.active AND l.load_type = 'RECEIVING' AND l.status NOT IN ('COMPLETED', 'CANCELLED')
           AND EXISTS (SELECT 1 FROM lots lo WHERE lo.pallet_id = pa.id AND lo.status = 'INCOMING' AND lo.active)
           AND (? = 0 OR l.warehouse_id = ?) AND (l.expected_delivery IS NULL OR datetime(l.expected_delivery) < datetime(?))",
    )
    .bind(wh)
    .bind(wh)
    .bind(range_end.format("%Y-%m-%d %H:%M:%S").to_string())
    .fetch_all(&mut *conn)
    .await?;
    for (w, at, units, lines) in inbound {
        for k in [kind::RECEIVE, kind::PUTAWAY] {
            work.push(Work { warehouse_id: w, kind: k, at, units, lines: lines.max(1), before: false });
        }
    }
    // Outbound: what is left to pick of each open order line
    let lines: Vec<(i64, Option<DateTime<Utc>>, i64)> = query_as(
        "SELECT o.warehouse_id,
            COALESCE((SELECT MIN(w.cutoff_at) FROM wave_orders wo JOIN waves w ON w.id = wo.wave_id
                      WHERE wo.order_id = o.id AND w.active AND w.status NOT IN ('DONE', 'CANCELLED')), o.requested_ship_date),
            ol.qty_ordered - COALESCE((SELECT SUM(p.qty) FROM picks p WHERE p.order_line_id = ol.id AND p.active AND p.status NOT IN ('PENDING', 'CANCELLED')), 0)
         FROM order_lines ol JOIN orders o ON o.id = ol.order_id
         WHERE ol.active AND o.active AND o.status NOT IN ('PICKED', 'SHIPPED', 'CANCELLED', 'ON_HOLD') AND (? = 0 OR o.warehouse_id = ?)",
    )
    .bind(wh)
    .bind(wh)
    .fetch_all(&mut *conn)
    .await?;
    for (w, at, left) in lines {
        if left > 0 {
            work.push(Work { warehouse_id: w, kind: kind::PICK, at, units: left, lines: 1, before: true });
        }
    }
    // Counts: the first shift of their day; the lots at the location are its lines
    let counts: Vec<(i64, String, i64, i64)> = query_as(
        "SELECT c.warehouse_id, c.scheduled_for,
            COALESCE((SELECT SUM(l.item_qty) FROM lots l WHERE l.storage_id = c.storage_id AND l.active), 0),
            COALESCE((SELECT COUNT(*) FROM lots l WHERE l.storage_id = c.storage_id AND l.active), 0)
         FROM cycle_counts c WHERE c.active AND c.status = 'PENDING' AND (? = 0 OR c.warehouse_id = ?) AND date(c.scheduled_for) <= ?",
    )
    .bind(wh)
    .bind(wh)
    .bind(q.to.to_string())
    .fetch_all(&mut *conn)
    .await?;
    for (w, day, units, lines) in counts {
        let at = NaiveDate::parse_from_str(&day[..day.len().min(10)], "%Y-%m-%d").ok().and_then(|d| {
            shifts.iter().filter(|s| s.warehouse_id == w && s.shift_id.get(..10) == Some(&d.to_string()[..])).map(|s| s.start_time).next()
        });
        work.push(Work { warehouse_id: w, kind: kind::COUNT, at, units, lines: lines.max(1), before: false });
    }
    // Live tasks not counted above: in the shift running now
    let live: Vec<(i64, String, i64, i64)> = query_as(sqlx::AssertSqlSafe(format!(
        "SELECT t.warehouse_id, t.kind, {}, {} FROM work_tasks t
         WHERE t.active AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS') AND t.kind IN ('PUTAWAY', 'MOVE', 'REPLENISH')
           AND (? = 0 OR t.warehouse_id = ?)
           AND NOT (t.kind = 'PUTAWAY' AND EXISTS (SELECT 1 FROM lots lo WHERE lo.pallet_id = t.pallet_id AND lo.status = 'INCOMING'))",
        super::service::UNITS_SQL,
        super::service::LINES_SQL
    )))
    .bind(wh)
    .bind(wh)
    .fetch_all(&mut *conn)
    .await?;
    for (w, k, units, lines) in live {
        let k = kind::ALL.iter().copied().find(|x| *x == k).unwrap_or(kind::MOVE);
        work.push(Work { warehouse_id: w, kind: k, at: None, units, lines, before: false });
    }

    // ---------------------------------------------------------------- required hours
    let factor = 100.0 / utilization / 3600.0;
    let mut standards: HashMap<(i64, &str), Option<LaborStandard>> = HashMap::new();
    let mut known: BTreeMap<(usize, &str), KindPlan> = BTreeMap::new();
    let mut unplaced = 0.0;
    for w in &work {
        if !standards.contains_key(&(w.warehouse_id, w.kind)) {
            let s = standard_for(conn, w.warehouse_id, w.kind).await?;
            standards.insert((w.warehouse_id, w.kind), s);
        }
        let seconds = standards[&(w.warehouse_id, w.kind)].as_ref().map(|s| s.seconds(w.units, w.lines, 0.0)).unwrap_or(0.0);
        match place(&shifts, w, now) {
            Some(i) => {
                let k = known.entry((i, w.kind)).or_insert_with(|| KindPlan { kind: w.kind.to_string(), ..Default::default() });
                k.tasks += 1;
                k.units += w.units;
                k.lines += w.lines;
                k.required_hours += seconds * factor;
            }
            None => {
                // Due after the period, or before it with no shift running now
                if w.at.is_none_or(|at| at < range_end) {
                    unplaced += seconds * factor;
                }
            }
        }
    }

    // ---------------------------------------------------------------- each shift
    let mut out = Vec::new();
    for (i, s) in shifts.iter().enumerate() {
        // Baseline: the same hours on the last four same weekdays
        let mut baseline: HashMap<String, f64> = HashMap::new();
        for week in 1..=4 {
            let (a, b) = (s.start_time - Duration::weeks(week), s.end_time - Duration::weeks(week));
            let rows: Vec<(String, f64)> = query_as(
                "SELECT kind, COALESCE(SUM(standard_seconds), 0.0) FROM work_tasks
                 WHERE active AND status IN ('DONE', 'SHORT') AND standard_id IS NOT NULL AND warehouse_id = ?
                   AND datetime(finished_at) >= datetime(?) AND datetime(finished_at) < datetime(?)
                 GROUP BY kind",
            )
            .bind(s.warehouse_id)
            .bind(a.format("%Y-%m-%d %H:%M:%S").to_string())
            .bind(b.format("%Y-%m-%d %H:%M:%S").to_string())
            .fetch_all(&mut *conn)
            .await?;
            for (k, seconds) in rows {
                *baseline.entry(k).or_default() += seconds * factor / 4.0;
            }
        }
        // Who is on it, and what they may do
        let people: Vec<(i64, String)> = query_as(
            "SELECT u.id, u.role FROM shift_workers sw JOIN workers w ON w.id = sw.worker_id JOIN users u ON u.id = w.user_id
             WHERE sw.shift_id = ? AND sw.active AND w.active AND u.active",
        )
        .bind(s.id)
        .fetch_all(&mut *conn)
        .await?;
        let mut able: HashMap<String, i64> = HashMap::new();
        for (user_id, role) in &people {
            let user = AuthenticatedUser { user_id: *user_id, role: role.clone(), api_key_id: None };
            for k in floor::kinds_for(conn, &user).await? {
                *able.entry(k).or_default() += 1;
            }
        }
        let length = (s.end_time - s.start_time).num_minutes() as f64;
        let hours_per_worker = ((length - break_minutes as f64) / 60.0).max(0.0);
        let mut kinds: Vec<KindPlan> = Vec::new();
        for k in kind::ALL {
            let mut kp = known.remove(&(i, k)).unwrap_or_else(|| KindPlan { kind: k.to_string(), ..Default::default() });
            kp.baseline_hours = baseline.get(k).copied().unwrap_or(0.0);
            kp.able_workers = able.get(k).copied().unwrap_or(0);
            kp.required_hours = round(kp.required_hours);
            kp.baseline_hours = round(kp.baseline_hours);
            if kp.tasks > 0 || kp.baseline_hours > 0.0 {
                kinds.push(kp);
            }
        }
        let required: f64 = kinds.iter().map(|k| k.required_hours).sum();
        let base: f64 = kinds.iter().map(|k| k.baseline_hours).sum();
        let workers = people.len() as i64;
        let scheduled = workers as f64 * hours_per_worker;
        let needed = required.max(base);
        let people_needed = if hours_per_worker > 0.0 { (needed / hours_per_worker - 1e-9).ceil().max(0.0) as i64 } else { 0 };
        out.push(ShiftPlan {
            id: s.id,
            warehouse_id: s.warehouse_id,
            shift_id: s.shift_id.clone(),
            date: NaiveDate::parse_from_str(s.shift_id.get(..10).unwrap_or(""), "%Y-%m-%d").unwrap_or(s.start_time.date_naive()),
            number: shift_number(&s.shift_id),
            start_time: s.start_time,
            end_time: s.end_time,
            hours_per_worker: round(hours_per_worker),
            workers,
            scheduled_hours: round(scheduled),
            required_hours: round(required),
            baseline_hours: round(base),
            needed_hours: round(needed),
            gap_hours: round(scheduled - needed),
            people_needed,
            gap_people: workers - people_needed,
            kinds,
        });
    }
    Ok(LaborPlan {
        warehouse_id: wh,
        from: q.from,
        to: q.to,
        utilization,
        historical_utilization: historical_utilization(conn, wh).await?,
        break_minutes,
        shifts: out,
        unplaced_hours: round(unplaced),
        computed_at: now,
    })
}

fn round(v: f64) -> f64 {
    // + 0.0: an empty sum is -0.0
    (v * 100.0).round() / 100.0 + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> DateTime<Utc> {
        chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap().and_utc()
    }

    fn shift(id: i64, wh: i64, start: &str, end: &str) -> ShiftRow {
        ShiftRow { id, warehouse_id: wh, shift_id: format!("{}-{id}", &start[..10]), start_time: at(start), end_time: at(end) }
    }

    #[test]
    fn work_is_placed_in_its_shift() {
        let shifts = vec![
            shift(1, 1, "2026-12-18 08:00:00", "2026-12-18 16:00:00"),
            shift(2, 1, "2026-12-18 16:00:00", "2026-12-19 00:00:00"),
            shift(3, 2, "2026-12-18 08:00:00", "2026-12-18 16:00:00"),
            shift(4, 1, "2026-12-19 08:00:00", "2026-12-19 16:00:00"),
        ];
        let now = at("2026-12-18 09:00:00");
        let w = |at_: Option<&str>, before: bool| Work { warehouse_id: 1, kind: kind::PICK, at: at_.map(at), units: 1, lines: 1, before };
        // Expected at 17:00: the second shift; at 07:00 tomorrow: no shift has it
        assert_eq!(place(&shifts, &w(Some("2026-12-18 17:00:00"), false), now), Some(1));
        assert_eq!(place(&shifts, &w(Some("2026-12-19 07:00:00"), false), now), None);
        // Due tomorrow at 10:00: picked in the last shift starting before then
        assert_eq!(place(&shifts, &w(Some("2026-12-19 10:00:00"), true), now), Some(3));
        // Due tomorrow at 07:00: the evening shift
        assert_eq!(place(&shifts, &w(Some("2026-12-19 07:00:00"), true), now), Some(1));
        // Late, or now: the shift running now
        assert_eq!(place(&shifts, &w(Some("2026-12-17 10:00:00"), true), now), Some(0));
        assert_eq!(place(&shifts, &w(None, false), now), Some(0));
        // Due long after the period: not in it
        assert_eq!(place(&shifts, &w(Some("2027-01-30 10:00:00"), true), now), None);
        assert_eq!(shift_number("2026-12-18-3"), 3);
    }
}
