//! The route call (agent_docs/design.md §25.9): the order to visit a set of locations (a wave's
//! open tasks, some tasks, or locations), walking the published layout's aisles.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sqlx::{query_as, SqliteConnection};
use utoipa::ToSchema;

use super::model::LayoutObject;
use super::paths::{order_stops, Walks, MAX_STOPS};
use crate::common::{FlowError, FlowResult};

/// What to route: one of a wave (its open pick tasks), some tasks, or some locations.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RouteDto {
    pub wave_id: Option<i64>,
    pub task_ids: Option<Vec<i64>>,
    pub storage_ids: Option<Vec<i64>>,
}

/// A location to visit, with the tasks there.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RouteStop {
    pub storage_id: i64,
    pub name: String,
    pub task_ids: Vec<i64>,
    /// Where it is reached from, in floor millimetres (none when it isn't on the plan)
    pub x: Option<i64>,
    pub y: Option<i64>,
}

/// The stops in the order to visit them, and the walk.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    /// In walking order; stops not on the plan come last, in walk order
    pub stops: Vec<RouteStop>,
    /// The points walked through, in floor millimetres, from the first stop to the last
    pub path: Vec<[i64; 2]>,
    /// The walk's length in millimetres, between the stops on the plan
    pub length: i64,
    /// The same stops visited in the current walk order (region, pick sequence, name), for comparison
    pub walk_order_length: i64,
    /// Whether the walk follows aisles (false: straight lines, as the published layout has none)
    pub uses_aisles: bool,
}

#[derive(sqlx::FromRow)]
struct Loc {
    id: i64,
    name: String,
    region: String,
    seq: Option<i64>,
    x: Option<i64>,
    y: Option<i64>,
}

pub async fn route(warehouse_id: i64, body: &RouteDto, conn: &mut SqliteConnection) -> FlowResult<Route> {
    let given = [body.wave_id.is_some(), body.task_ids.is_some(), body.storage_ids.is_some()].iter().filter(|b| **b).count();
    if given != 1 {
        return Err(FlowError::Invalid("Give one of waveId, taskIds or storageIds".to_string()));
    }
    // Each location to visit, with its tasks
    let pairs: Vec<(i64, Option<i64>)> = if let Some(storage_ids) = &body.storage_ids {
        storage_ids.iter().map(|s| (*s, None)).collect()
    } else {
        const STORAGE: &str = "SELECT t.id, COALESCE(lo.storage_id, t.from_storage_id) FROM work_tasks t
            LEFT JOIN picks p ON p.id = t.pick_id
            LEFT JOIN lots lo ON lo.id = COALESCE(t.lot_id, p.lot_id)
            WHERE t.warehouse_id = ? AND t.active";
        let rows: Vec<(i64, Option<i64>)> = if let Some(wave_id) = body.wave_id {
            query_as(sqlx::AssertSqlSafe(format!("{STORAGE} AND t.wave_id = ? AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')")))
                .bind(warehouse_id)
                .bind(wave_id)
                .fetch_all(&mut *conn)
                .await?
        } else {
            let ids = body.task_ids.clone().unwrap_or_default();
            let rows: Vec<(i64, Option<i64>)> = query_as(sqlx::AssertSqlSafe(format!("{STORAGE} AND t.id IN (SELECT value FROM json_each(?))")))
                .bind(warehouse_id)
                .bind(serde_json::to_string(&ids).unwrap_or_default())
                .fetch_all(&mut *conn)
                .await?;
            if let Some(missing) = ids.iter().find(|id| !rows.iter().any(|r| r.0 == **id)) {
                return Err(FlowError::NotFound(format!("Task {missing} in this warehouse")));
            }
            rows
        };
        rows.into_iter().filter_map(|(task, storage)| storage.map(|s| (s, Some(task)))).collect()
    };
    let mut tasks: HashMap<i64, Vec<i64>> = HashMap::new();
    for (storage, task) in &pairs {
        let at = tasks.entry(*storage).or_default();
        if let Some(t) = task {
            at.push(*t);
        }
    }
    if tasks.len() > MAX_STOPS {
        return Err(FlowError::Invalid(format!("A route may have at most {MAX_STOPS} stops; this one has {}", tasks.len())));
    }
    let ids: Vec<i64> = tasks.keys().copied().collect();
    let mut locs: Vec<Loc> = query_as(
        "SELECT id, name, COALESCE(storage_region, '') AS region, pick_sequence AS seq,
            -- where it is reached from; for a location only on the old floor map, its centre (inches to mm)
            COALESCE(access_x, pos_x, CAST(ROUND((map_x + COALESCE(map_width, 0) / 2.0) * 25.4) AS INTEGER)) AS x,
            COALESCE(access_y, pos_y, CAST(ROUND((map_y + COALESCE(map_height, 0) / 2.0) * 25.4) AS INTEGER)) AS y
         FROM storage_space WHERE warehouse_id = ? AND id IN (SELECT value FROM json_each(?))",
    )
    .bind(warehouse_id)
    .bind(serde_json::to_string(&ids).unwrap_or_default())
    .fetch_all(&mut *conn)
    .await?;
    if body.storage_ids.is_some() {
        if let Some(missing) = ids.iter().find(|id| !locs.iter().any(|l| l.id == **id)) {
            return Err(FlowError::NotFound(format!("Location {missing} in this warehouse")));
        }
    }
    // The current walk order, as pickers see it (tasks::service's WALK_ORDER)
    locs.sort_by(|a, b| {
        a.region.cmp(&b.region).then(a.seq.is_none().cmp(&b.seq.is_none())).then(a.seq.cmp(&b.seq)).then(a.name.cmp(&b.name)).then(a.id.cmp(&b.id))
    });
    let (placed, unplaced): (Vec<Loc>, Vec<Loc>) = locs.into_iter().partition(|l| l.x.is_some() && l.y.is_some());

    let objects = published_objects(warehouse_id, conn).await?;
    let uses_aisles = objects.iter().any(|o| o.kind == "AISLE");
    let points: Vec<(f64, f64)> = placed.iter().map(|l| (l.x.unwrap_or(0) as f64, l.y.unwrap_or(0) as f64)).collect();
    let walks = Walks::new(&objects, &points);
    let walk_order: Vec<usize> = (0..placed.len()).collect();
    let walk_order_length = walks.length(&walk_order);
    let mut order = order_stops(&walks.d, 0);
    if walks.length(&order) > walk_order_length {
        order = walk_order;
    }
    let mut path: Vec<[i64; 2]> = Vec::new();
    if let Some(first) = order.first() {
        path.push([points[*first].0.round() as i64, points[*first].1.round() as i64]);
    }
    for w in order.windows(2) {
        for p in walks.path(w[0], w[1]) {
            let p = [p.0.round() as i64, p.1.round() as i64];
            if path.last() != Some(&p) {
                path.push(p);
            }
        }
    }
    let stop = |l: &Loc, tasks: &mut HashMap<i64, Vec<i64>>| {
        let mut task_ids = tasks.remove(&l.id).unwrap_or_default();
        task_ids.sort();
        RouteStop { storage_id: l.id, name: l.name.clone(), task_ids, x: l.x, y: l.y }
    };
    let mut stops: Vec<RouteStop> = order.iter().map(|i| stop(&placed[*i], &mut tasks)).collect();
    stops.extend(unplaced.iter().map(|l| stop(l, &mut tasks)));
    Ok(Route { length: walks.length(&order).round() as i64, walk_order_length: walk_order_length.round() as i64, stops, path, uses_aisles })
}

/// The published layout's objects; none without one.
async fn published_objects(warehouse_id: i64, conn: &mut SqliteConnection) -> FlowResult<Vec<LayoutObject>> {
    let id: Option<i64> = sqlx::query_scalar("SELECT id FROM layout_versions WHERE warehouse_id = ? AND status = 'PUBLISHED'")
        .bind(warehouse_id)
        .fetch_optional(&mut *conn)
        .await?;
    match id {
        Some(id) => super::service::find_objects(id, conn).await,
        None => Ok(vec![]),
    }
}
