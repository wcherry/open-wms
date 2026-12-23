//! Space utilization (agent_docs/design.md §20.2).
//!
//! How full each location is by positions (outermost containers against `capacity`, as put-away
//! counts occupancy), by cube (stock volume against shelf volume) and by weight. Stock or
//! locations whose size isn't known are counted apart, never as zero. A snapshot per warehouse,
//! storage region and space type is kept daily for the trend, and a region above
//! `space_alert_pct` raises REGION_NEARLY_FULL.

use std::collections::BTreeMap;

use serde::Serialize;
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{AppState, FlowError, FlowResult};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};

/// One location's use.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocationSpace {
    pub storage_id: i64,
    pub name: String,
    /// '' when not set
    pub storage_region: String,
    pub space_type: String,
    pub positions_capacity: i64,
    pub positions_used: i64,
    /// Shelf volume; null when the location's size isn't known
    pub cube_capacity: Option<f64>,
    pub cube_used: f64,
    /// Base units stored here whose size isn't known (not in `cubeUsed`)
    pub cube_unknown_units: i64,
    pub weight_used: f64,
    /// Base units stored here whose weight isn't known
    pub weight_unknown_units: i64,
    pub empty: bool,
}

const LOCATIONS: &str = "WITH unit AS (
        SELECT i.sku,
            CAST(COALESCE(u.width, i.default_uom_width) AS REAL) * CAST(COALESCE(u.height, i.default_uom_height) AS REAL)
                * CAST(COALESCE(u.depth, i.default_uom_depth) AS REAL) AS vol,
            CAST(COALESCE(u.weight, i.default_uom_weight) AS REAL) AS wt
        FROM items i LEFT JOIN item_uoms u ON u.item_id = i.id AND u.is_base AND u.active),
    stock AS (
        SELECT l.storage_id,
            SUM(CASE WHEN un.vol > 0 THEN l.item_qty * un.vol ELSE 0 END) AS cube,
            SUM(CASE WHEN un.vol > 0 THEN 0 ELSE l.item_qty END) AS cube_unknown,
            SUM(CASE WHEN un.wt > 0 THEN l.item_qty * un.wt ELSE 0 END) AS weight,
            SUM(CASE WHEN un.wt > 0 THEN 0 ELSE l.item_qty END) AS weight_unknown,
            COUNT(DISTINCT COALESCE(p.parent_id, l.pallet_id)) AS positions
        FROM lots l LEFT JOIN unit un ON un.sku = l.sku LEFT JOIN pallets p ON p.id = l.pallet_id
        WHERE l.warehouse_id = ? AND l.status = 'STORED' AND l.active AND l.storage_id IS NOT NULL
        GROUP BY l.storage_id)
    SELECT ss.id AS storage_id, ss.name, COALESCE(ss.storage_region, '') AS storage_region, COALESCE(ss.space_type, '') AS space_type,
        MAX(COALESCE(ss.capacity, 1), 0) AS positions_capacity,
        COALESCE(st.positions, 0) AS positions_used,
        CASE WHEN CAST(ss.shelf_width AS REAL) > 0 AND CAST(ss.shelf_height AS REAL) > 0 AND CAST(ss.shelf_depth AS REAL) > 0
            THEN CAST(ss.shelf_width AS REAL) * CAST(ss.shelf_height AS REAL) * CAST(ss.shelf_depth AS REAL) END AS cube_capacity,
        CAST(COALESCE(st.cube, 0) AS REAL) AS cube_used,
        COALESCE(st.cube_unknown, 0) AS cube_unknown_units,
        CAST(COALESCE(st.weight, 0) AS REAL) AS weight_used,
        COALESCE(st.weight_unknown, 0) AS weight_unknown_units,
        st.storage_id IS NULL AS empty
    FROM storage_space ss LEFT JOIN stock st ON st.storage_id = ss.id
    WHERE ss.warehouse_id = ? AND ss.active
    ORDER BY storage_region, ss.name";

pub async fn locations(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<LocationSpace>> {
    Ok(query_as(LOCATIONS).bind(warehouse_id).bind(warehouse_id).fetch_all(&mut *conn).await?)
}

/// Use summed over a group of locations.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SpaceGroup {
    /// The region, the type, or the location's name, by `groupBy`; null for the warehouse
    pub key: Option<String>,
    pub locations: i64,
    pub locations_empty: i64,
    /// Locations without a shelf size (left out of `cubeCapacity`)
    pub locations_unknown_size: i64,
    pub positions_capacity: i64,
    pub positions_used: i64,
    /// % of positions used; null without capacity
    pub positions_pct: Option<f64>,
    pub cube_capacity: f64,
    /// Stock volume in the locations whose size is known
    pub cube_used: f64,
    /// % of cube used; null when no location has a known size
    pub cube_pct: Option<f64>,
    pub cube_unknown_units: i64,
    pub weight_used: f64,
    pub weight_unknown_units: i64,
}

fn pct(used: f64, capacity: f64) -> Option<f64> {
    (capacity > 0.0).then(|| (used * 1000.0 / capacity).round() / 10.0)
}

impl SpaceGroup {
    fn add(&mut self, l: &LocationSpace) {
        self.locations += 1;
        self.locations_empty += l.empty as i64;
        self.positions_capacity += l.positions_capacity;
        self.positions_used += l.positions_used;
        match l.cube_capacity {
            Some(c) => {
                self.cube_capacity += c;
                self.cube_used += l.cube_used;
            }
            None => self.locations_unknown_size += 1,
        }
        self.cube_unknown_units += l.cube_unknown_units;
        self.weight_used += l.weight_used;
        self.weight_unknown_units += l.weight_unknown_units;
    }

    fn finish(mut self) -> Self {
        self.positions_pct = pct(self.positions_used as f64, self.positions_capacity as f64);
        self.cube_pct = pct(self.cube_used, self.cube_capacity);
        self.cube_capacity = (self.cube_capacity * 100.0).round() / 100.0;
        self.cube_used = (self.cube_used * 100.0).round() / 100.0;
        self.weight_used = (self.weight_used * 100.0).round() / 100.0;
        self
    }

    /// The fuller of positions and cube, in %.
    pub fn fullest_pct(&self) -> f64 {
        self.positions_pct.unwrap_or(0.0).max(self.cube_pct.unwrap_or(0.0))
    }
}

pub mod group_by {
    pub const WAREHOUSE: &str = "warehouse";
    pub const REGION: &str = "region";
    pub const TYPE: &str = "type";
    pub const LOCATION: &str = "location";
    pub const ALL: [&str; 4] = [WAREHOUSE, REGION, TYPE, LOCATION];
}

/// Sums locations by `by` (see [`group_by`]).
pub fn group(rows: &[LocationSpace], by: &str) -> Vec<SpaceGroup> {
    let mut groups: BTreeMap<Option<String>, SpaceGroup> = BTreeMap::new();
    for l in rows {
        let key = match by {
            group_by::REGION => Some(l.storage_region.clone()),
            group_by::TYPE => Some(l.space_type.clone()),
            group_by::LOCATION => Some(l.name.clone()),
            _ => None,
        };
        groups.entry(key.clone()).or_insert_with(|| SpaceGroup { key, ..Default::default() }).add(l);
    }
    groups.into_values().map(SpaceGroup::finish).collect()
}

/// Utilization now.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Utilization {
    pub warehouse_id: i64,
    pub group_by: String,
    pub total: SpaceGroup,
    pub groups: Vec<SpaceGroup>,
    /// Each location, for the floor map; only with groupBy=location
    pub locations: Vec<LocationSpace>,
    /// `space_alert_pct`
    pub alert_pct: i64,
}

pub async fn utilization(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64, by: &str) -> FlowResult<Utilization> {
    if !group_by::ALL.contains(&by) {
        return Err(FlowError::Invalid(format!("groupBy is one of {}", group_by::ALL.join(", "))));
    }
    let rows = locations(conn, warehouse_id).await?;
    let total = group(&rows, group_by::WAREHOUSE).into_iter().next().unwrap_or_else(|| SpaceGroup::default().finish());
    Ok(Utilization {
        warehouse_id,
        group_by: by.to_string(),
        total,
        groups: group(&rows, by),
        locations: if by == group_by::LOCATION { rows } else { vec![] },
        alert_pct: app.get_setting_as_i64_or_default(warehouse_id, "space_alert_pct", 90),
    })
}

/// Takes (or retakes) today's snapshot of a warehouse, prunes ones older than
/// `space_snapshot_days`, and raises or clears REGION_NEARLY_FULL. Returns the rows stored.
pub async fn snapshot(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64) -> FlowResult<i64> {
    let rows = locations(conn, warehouse_id).await?;
    let mut by: BTreeMap<(String, String), SpaceGroup> = BTreeMap::new();
    for l in &rows {
        by.entry((l.storage_region.clone(), l.space_type.clone())).or_default().add(l);
    }
    query("DELETE FROM space_snapshots WHERE warehouse_id = ? AND snapshot_on = date('now')").bind(warehouse_id).execute(&mut *conn).await?;
    for ((region, space_type), g) in &by {
        query(
            "INSERT INTO space_snapshots (snapshot_on, warehouse_id, storage_region, space_type, locations, locations_empty, locations_unknown_size,
                positions_capacity, positions_used, cube_capacity, cube_used, cube_unknown_units, weight_used, weight_unknown_units)
             VALUES (date('now'), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(warehouse_id)
        .bind(region)
        .bind(space_type)
        .bind(g.locations)
        .bind(g.locations_empty)
        .bind(g.locations_unknown_size)
        .bind(g.positions_capacity)
        .bind(g.positions_used)
        .bind(g.cube_capacity)
        .bind(g.cube_used)
        .bind(g.cube_unknown_units)
        .bind(g.weight_used)
        .bind(g.weight_unknown_units)
        .execute(&mut *conn)
        .await?;
    }
    let keep = app.get_setting_as_i64_or_default(warehouse_id, "space_snapshot_days", 730).max(1);
    query("DELETE FROM space_snapshots WHERE warehouse_id = ? AND snapshot_on < date('now', '-' || ? || ' days')")
        .bind(warehouse_id)
        .bind(keep)
        .execute(&mut *conn)
        .await?;
    Ok(by.len() as i64)
}

/// A region above the alert level; cross-dock lanes are left out, since they are meant to empty.
pub fn nearly_full(rows: &[LocationSpace], alert_pct: f64) -> Vec<(String, SpaceGroup)> {
    let stored: Vec<LocationSpace> = rows.iter().filter(|l| l.space_type != "CROSS_DOCK" && !l.storage_region.is_empty()).cloned().collect();
    group(&stored, group_by::REGION)
        .into_iter()
        .filter(|g| g.fullest_pct() >= alert_pct)
        .map(|g| (g.key.clone().unwrap_or_default(), g))
        .collect()
}

/// Raises REGION_NEARLY_FULL for each region at or above `space_alert_pct` (0 turns it off) and
/// resolves the open ones of regions that are below it again. Returns how many were raised.
pub async fn region_alerts(app: &AppState, warehouse_id: i64) -> FlowResult<usize> {
    let alert = app.get_setting_as_i64_or_default(warehouse_id, "space_alert_pct", 90);
    let mut conn = app.pool.acquire().await?;
    let rows = locations(&mut conn, warehouse_id).await?;
    // A region is referred to by its first location
    let first: BTreeMap<String, i64> = rows.iter().fold(BTreeMap::new(), |mut m, l| {
        let e = m.entry(l.storage_region.clone()).or_insert(l.storage_id);
        *e = (*e).min(l.storage_id);
        m
    });
    let full = if alert > 0 { nearly_full(&rows, alert as f64) } else { vec![] };
    let full_refs: Vec<i64> = full.iter().filter_map(|(r, _)| first.get(r).copied()).collect();
    let open: Vec<i64> = query_scalar("SELECT ref_id FROM exceptions WHERE warehouse_id = ? AND code = ? AND status = 'NEW' AND active")
        .bind(warehouse_id)
        .bind(ExceptionCode::RegionNearlyFull as i32)
        .fetch_all(&mut *conn)
        .await?;
    for r in open.iter().filter(|r| !full_refs.contains(r)) {
        query("UPDATE exceptions SET status = 'RESOLVED', resolve_note = 'Below the alert level again', updated_at = CURRENT_TIMESTAMP
               WHERE warehouse_id = ? AND code = ? AND ref_id = ? AND status = 'NEW' AND active")
            .bind(warehouse_id)
            .bind(ExceptionCode::RegionNearlyFull as i32)
            .bind(r)
            .execute(&mut *conn)
            .await?;
    }
    drop(conn);
    let mut raised = 0;
    for (region, g) in full {
        let Some(ref_id) = first.get(&region).copied() else { continue };
        let what = match (g.positions_pct, g.cube_pct) {
            (Some(p), Some(c)) => format!("{p}% of positions and {c}% of volume"),
            (Some(p), None) => format!("{p}% of positions"),
            (None, Some(c)) => format!("{c}% of volume"),
            (None, None) => continue,
        };
        let ex = ExceptionDto::new(
            format!("Region {region} is nearly full: {what} used (alert at {alert}%)"),
            warehouse_id,
            ExceptionLevel::Warning,
            ExceptionCode::RegionNearlyFull,
            ref_id,
        );
        if add_unique_exception(ex, app).await? {
            raised += 1;
        }
    }
    Ok(raised)
}

/// Snapshots and region alerts for every active warehouse (the daily job).
pub async fn snapshot_all(app: &AppState) -> FlowResult<(i64, usize)> {
    let warehouses: Vec<i64> = query_scalar("SELECT id FROM warehouses WHERE active ORDER BY id").fetch_all(&app.pool).await?;
    let (mut rows, mut raised) = (0, 0);
    for w in warehouses {
        let mut trans = crate::db::begin_write(&app.pool).await?;
        rows += snapshot(&mut trans, app, w).await?;
        trans.commit().await?;
        raised += region_alerts(app, w).await?;
    }
    Ok((rows, raised))
}

/// A day of the trend.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SpaceDay {
    pub snapshot_on: String,
    pub locations: i64,
    pub locations_empty: i64,
    pub positions_capacity: i64,
    pub positions_used: i64,
    pub positions_pct: Option<f64>,
    pub cube_capacity: f64,
    pub cube_used: f64,
    pub cube_pct: Option<f64>,
    pub cube_unknown_units: i64,
    pub weight_used: f64,
}

/// The daily trend of a warehouse, or of one region or space type, over the last `days`.
pub async fn history(conn: &mut SqliteConnection, warehouse_id: i64, region: Option<&str>, space_type: Option<&str>, days: i64) -> FlowResult<Vec<SpaceDay>> {
    let mut rows: Vec<SpaceDay> = query_as(
        "SELECT CAST(snapshot_on AS TEXT) AS snapshot_on, SUM(locations) AS locations, SUM(locations_empty) AS locations_empty,
            SUM(positions_capacity) AS positions_capacity, SUM(positions_used) AS positions_used, NULL AS positions_pct,
            ROUND(SUM(cube_capacity), 2) AS cube_capacity, ROUND(SUM(cube_used), 2) AS cube_used, NULL AS cube_pct,
            SUM(cube_unknown_units) AS cube_unknown_units, ROUND(SUM(weight_used), 2) AS weight_used
         FROM space_snapshots
         WHERE warehouse_id = ? AND (? IS NULL OR storage_region = ?) AND (? IS NULL OR space_type = ?)
           AND snapshot_on >= date('now', '-' || ? || ' days')
         GROUP BY snapshot_on ORDER BY snapshot_on",
    )
    .bind(warehouse_id)
    .bind(region)
    .bind(region)
    .bind(space_type)
    .bind(space_type)
    .bind(days.clamp(1, 3650))
    .fetch_all(&mut *conn)
    .await?;
    for r in &mut rows {
        r.positions_pct = pct(r.positions_used as f64, r.positions_capacity as f64);
        r.cube_pct = pct(r.cube_used, r.cube_capacity);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(region: &str, cap: i64, used: i64, cube: Option<f64>, cube_used: f64) -> LocationSpace {
        LocationSpace {
            storage_id: 1,
            name: format!("{region}-{cap}-{used}"),
            storage_region: region.into(),
            space_type: "SHELF".into(),
            positions_capacity: cap,
            positions_used: used,
            cube_capacity: cube,
            cube_used,
            cube_unknown_units: 0,
            weight_used: 0.0,
            weight_unknown_units: 0,
            empty: used == 0,
        }
    }

    #[test]
    fn groups_sum_and_unknown_sizes_stay_out_of_cube() {
        let rows = vec![loc("A", 2, 2, Some(100.0), 50.0), loc("A", 2, 0, None, 0.0), loc("B", 1, 1, Some(10.0), 10.0)];
        let g = group(&rows, group_by::REGION);
        assert_eq!(g.len(), 2);
        let a = &g[0];
        assert_eq!((a.locations, a.locations_empty, a.locations_unknown_size, a.positions_used, a.positions_capacity), (2, 1, 1, 2, 4));
        assert_eq!((a.positions_pct, a.cube_pct), (Some(50.0), Some(50.0)));
        let w = &group(&rows, group_by::WAREHOUSE)[0];
        assert_eq!((w.key.clone(), w.cube_capacity, w.cube_used), (None, 110.0, 60.0));
        // Only sizes unknown: no cube %
        assert_eq!(group(&[loc("C", 1, 1, None, 0.0)], group_by::REGION)[0].cube_pct, None);
    }

    #[test]
    fn a_region_is_nearly_full_by_positions_or_cube() {
        let rows = vec![loc("A", 10, 9, Some(100.0), 10.0), loc("B", 10, 1, Some(100.0), 95.0), loc("C", 10, 1, Some(100.0), 10.0), loc("", 1, 1, None, 0.0)];
        let full: Vec<String> = nearly_full(&rows, 90.0).into_iter().map(|(r, _)| r).collect();
        assert_eq!(full, vec!["A", "B"], "no region set: left out");
    }
}
