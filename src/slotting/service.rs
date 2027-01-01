//! Slotting optimization (agent_docs/design.md §20.3).
//!
//! Each location gets a travel cost: the map distance from its centre to the nearest active
//! OUTBOUND or BOTH dock, or its `pick_sequence` where the warehouse has no mapped dock, plus a
//! penalty for a shelf outside the golden zone. A run ranks slots (a pick face, or for scope ALL
//! also a location holding one SKU) by velocity and pairs the fastest SKUs with cheaper
//! locations they fit: by trading places with a slower SKU (a swap) or, for ALL, by moving to an
//! empty location. Nothing moves until a planner applies the moves: each becomes MOVE tasks, and
//! a pick face follows its stock when the stock arrives.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sqlx::{query, query_as, query_scalar, FromRow, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{AppState, FlowError, FlowResult};

pub mod scope {
    pub const PICK_FACES: &str = "PICK_FACES";
    pub const ALL: &str = "ALL";
}

pub mod cost_mode {
    pub const MAP: &str = "MAP";
    pub const SEQUENCE: &str = "SEQUENCE";
}

/// `work_tasks.ref_type` of a slotting move's tasks (`ref_id` = the move).
pub const TASK_REF: &str = "SLOTTING_MOVE";

/// The settings a run uses.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlotSettings {
    /// Shelf heights from `goldenZoneMin` to `goldenZoneMax` are the golden zone (waist height)
    pub golden_zone_min: f64,
    pub golden_zone_max: f64,
    /// Travel cost added per unit of height outside the golden zone
    pub golden_zone_weight: f64,
    pub max_moves: i64,
    /// Moves saving less (picks × travel) are left out
    pub min_saving: f64,
    /// Items heavier than this (per base unit) only go at or below the golden zone
    pub heavy_item_weight: f64,
    /// A run is refused when fewer of the candidate locations have a travel cost
    pub min_coverage_pct: i64,
}

pub fn settings(app: &AppState, warehouse_id: i64) -> SlotSettings {
    let n = |name: &str, default: i64| app.get_setting_as_i64_or_default(warehouse_id, name, default);
    let min = n("golden_zone_min", 24) as f64;
    SlotSettings {
        golden_zone_min: min,
        golden_zone_max: (n("golden_zone_max", 60) as f64).max(min),
        golden_zone_weight: n("golden_zone_weight", 2).max(0) as f64,
        max_moves: n("slotting_max_moves", 50).clamp(1, 1000),
        min_saving: n("slotting_min_saving", 1).max(0) as f64,
        heavy_item_weight: n("heavy_item_weight", 50).max(0) as f64,
        min_coverage_pct: n("slotting_min_coverage_pct", 50).clamp(0, 100),
    }
}

/// The penalty for a shelf at `level_height`: `golden_zone_weight` per unit outside the zone;
/// none when the height isn't known.
pub fn golden_penalty(level_height: Option<f64>, s: &SlotSettings) -> f64 {
    match level_height {
        Some(h) if h < s.golden_zone_min => (s.golden_zone_min - h) * s.golden_zone_weight,
        Some(h) if h > s.golden_zone_max => (h - s.golden_zone_max) * s.golden_zone_weight,
        _ => 0.0,
    }
}

pub fn in_golden_zone(level_height: Option<f64>, s: &SlotSettings) -> Option<bool> {
    level_height.map(|h| h >= s.golden_zone_min && h <= s.golden_zone_max)
}

/// The base travel cost: the distance from `centre` to the nearest dock (MAP), or the pick
/// sequence (SEQUENCE). None when the location lacks what the mode needs.
pub fn base_cost(mode: &str, centre: Option<(f64, f64)>, pick_sequence: Option<i64>, docks: &[(f64, f64)]) -> Option<f64> {
    if mode == cost_mode::MAP {
        let (x, y) = centre?;
        docks.iter().map(|(dx, dy)| ((x - dx).powi(2) + (y - dy).powi(2)).sqrt()).min_by(|a, b| a.total_cmp(b)).map(|d| (d * 10.0).round() / 10.0)
    } else {
        pick_sequence.map(|p| p as f64)
    }
}

/// A location as slotting sees it.
#[derive(Debug, Clone, Default, FromRow)]
pub struct Loc {
    pub id: i64,
    pub name: String,
    pub storage_region: Option<String>,
    pub space_type: Option<String>,
    pub map_x: Option<f64>,
    pub map_y: Option<f64>,
    pub map_width: Option<f64>,
    pub map_height: Option<f64>,
    pub pick_sequence: Option<i64>,
    pub level_height: Option<f64>,
    pub max_weight: Option<f64>,
    pub slottable: bool,
    pub temperature: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub depth: Option<f64>,
    pub face_id: Option<i64>,
    pub face_sku: Option<String>,
    /// SKUs stored here, comma separated
    pub skus: Option<String>,
    pub units: i64,
    /// Live move, replenish or pick tasks from or to it
    pub busy: i64,
    /// The location itself is on hold: it takes no new stock
    pub on_hold: bool,
}

impl Loc {
    fn centre(&self) -> Option<(f64, f64)> {
        Some((self.map_x? + self.map_width.unwrap_or(0.0) / 2.0, self.map_y? + self.map_height.unwrap_or(0.0) / 2.0))
    }

    pub fn sku_list(&self) -> Vec<String> {
        self.skus.as_deref().unwrap_or("").split(',').filter(|s| !s.is_empty()).map(String::from).collect()
    }
}

/// An item as slotting sees it: one base unit.
#[derive(Debug, Clone, Default, FromRow)]
pub struct Item {
    pub sku: String,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub depth: Option<f64>,
    pub weight: Option<f64>,
    pub temperture_min: Option<f64>,
    pub temperture_max: Option<f64>,
    pub hazmat: bool,
}

/// Why `item` (`qty` base units of it) can't be slotted into `loc`, or None if it can.
pub fn unfit(item: &Item, qty: i64, loc: &Loc, s: &SlotSettings) -> Option<String> {
    if !loc.slottable {
        return Some(format!("{} is not for slotting", loc.name));
    }
    if loc.on_hold {
        return Some(format!("{} is on hold", loc.name));
    }
    if let Some(t) = loc.space_type.as_deref().filter(|t| ["QUARANTINE", "CROSS_DOCK"].contains(t)) {
        return Some(format!("{} is a {t} location", loc.name));
    }
    if let (Some(w), Some(h), Some(d), Some(lw), Some(lh), Some(ld)) = (item.width, item.height, item.depth, loc.width, loc.height, loc.depth) {
        let mut unit = [w, h, d];
        let mut shelf = [lw, lh, ld];
        unit.sort_by(f64::total_cmp);
        shelf.sort_by(f64::total_cmp);
        if unit.iter().zip(shelf.iter()).any(|(u, s)| u > s) {
            return Some(format!("{} is too big for {}", item.sku, loc.name));
        }
    }
    if let (Some(w), Some(max)) = (item.weight, loc.max_weight)
        && w * qty as f64 > max
    {
        return Some(format!("{} units of {} weigh {} and {} takes {max}", qty, item.sku, w * qty as f64, loc.name));
    }
    if item.temperture_min.is_some() || item.temperture_max.is_some() {
        let (min, max) = (item.temperture_min.unwrap_or(f64::MIN), item.temperture_max.unwrap_or(f64::MAX));
        match loc.temperature {
            Some(t) if t >= min && t <= max => {}
            Some(t) => return Some(format!("{} needs another temperature than {}'s {t}°", item.sku, loc.name)),
            None => return Some(format!("{} needs a temperature and {} has none", item.sku, loc.name)),
        }
    }
    if item.hazmat {
        // D3: out of food and temperature-controlled storage, and out of the golden zone
        if loc.temperature.is_some() {
            return Some(format!("{} is hazmat and {} is temperature-controlled", item.sku, loc.name));
        }
        if in_golden_zone(loc.level_height, s) == Some(true) {
            return Some(format!("{} is hazmat and {} is in the golden zone", item.sku, loc.name));
        }
    }
    if let (Some(w), Some(h)) = (item.weight, loc.level_height)
        && s.heavy_item_weight > 0.0
        && w > s.heavy_item_weight
        && h > s.golden_zone_max
    {
        return Some(format!("{} is heavy and {} is above the golden zone", item.sku, loc.name));
    }
    None
}

/// A SKU in a location, to be slotted.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub storage_id: i64,
    pub face_id: Option<i64>,
    pub sku: String,
    /// Pick lines in the velocity window
    pub velocity: f64,
    pub cost: f64,
    pub qty: i64,
}

/// An empty location a SKU can move to.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub storage_id: i64,
    pub cost: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Proposal {
    /// `slots[a]` and `slots[b]` trade places; `a` is the faster
    Swap { a: usize, b: usize, saving: f64 },
    /// `slots[a]` moves to the empty `to`
    Move { a: usize, to: i64, to_cost: f64, saving: f64 },
}

impl Proposal {
    pub fn saving(&self) -> f64 {
        match self {
            Self::Swap { saving, .. } | Self::Move { saving, .. } => *saving,
        }
    }

    fn moves(&self) -> i64 {
        match self {
            Self::Swap { .. } => 2,
            Self::Move { .. } => 1,
        }
    }
}

/// The best moves: fastest SKUs first, each to the cheaper place it fits that saves most
/// (picks × travel), a place used once; those above `min_saving`, best first, at most
/// `max_moves` moves (a swap is two).
pub fn plan(slots: &[Slot], empties: &[Target], fits: impl Fn(&Slot, i64) -> bool, s: &SlotSettings) -> Vec<Proposal> {
    let mut order: Vec<usize> = (0..slots.len()).collect();
    order.sort_by(|&x, &y| slots[y].velocity.total_cmp(&slots[x].velocity).then(slots[y].cost.total_cmp(&slots[x].cost)).then(slots[x].sku.cmp(&slots[y].sku)));
    let mut used: HashSet<i64> = HashSet::new();
    let mut out = Vec::new();
    for &i in &order {
        let a = &slots[i];
        if a.velocity <= 0.0 {
            break;
        }
        if used.contains(&a.storage_id) {
            continue;
        }
        let mut best: Option<Proposal> = None;
        for (j, b) in slots.iter().enumerate() {
            if j == i || used.contains(&b.storage_id) || b.storage_id == a.storage_id || b.cost >= a.cost || b.velocity >= a.velocity {
                continue;
            }
            let saving = (a.velocity - b.velocity) * (a.cost - b.cost);
            if best.as_ref().is_none_or(|p| saving > p.saving()) && fits(a, b.storage_id) && fits(b, a.storage_id) {
                best = Some(Proposal::Swap { a: i, b: j, saving });
            }
        }
        for e in empties {
            if used.contains(&e.storage_id) || e.cost >= a.cost {
                continue;
            }
            let saving = a.velocity * (a.cost - e.cost);
            if best.as_ref().is_none_or(|p| saving > p.saving()) && fits(a, e.storage_id) {
                best = Some(Proposal::Move { a: i, to: e.storage_id, to_cost: e.cost, saving });
            }
        }
        match best {
            Some(p) if p.saving() >= s.min_saving.max(f64::MIN_POSITIVE) => {
                used.insert(a.storage_id);
                match &p {
                    Proposal::Swap { b, .. } => used.insert(slots[*b].storage_id),
                    Proposal::Move { to, .. } => used.insert(*to),
                };
                out.push(p);
            }
            _ => {}
        }
    }
    out.sort_by(|x, y| y.saving().total_cmp(&x.saving()));
    let mut moves = 0;
    out.into_iter()
        .take_while(|p| {
            moves += p.moves();
            moves <= s.max_moves
        })
        .collect()
}

/// Average travel cost per pick, weighted by velocity.
fn weighted_cost(slots: &[(f64, f64)]) -> Option<f64> {
    let v: f64 = slots.iter().map(|s| s.0).sum();
    (v > 0.0).then(|| (slots.iter().map(|s| s.0 * s.1).sum::<f64>() / v * 10.0).round() / 10.0)
}

/// Share (%) of A picks from golden zone locations, of those whose height is known.
fn golden_share(slots: &[(f64, Option<bool>)]) -> Option<f64> {
    let known: Vec<&(f64, Option<bool>)> = slots.iter().filter(|s| s.1.is_some()).collect();
    let v: f64 = known.iter().map(|s| s.0).sum();
    (v > 0.0).then(|| (known.iter().filter(|s| s.1 == Some(true)).map(|s| s.0).sum::<f64>() * 1000.0 / v).round() / 10.0)
}

const LOCATIONS: &str = "SELECT ss.id, ss.name, ss.storage_region, ss.space_type,
        CAST(ss.map_x AS REAL) AS map_x, CAST(ss.map_y AS REAL) AS map_y, CAST(ss.map_width AS REAL) AS map_width, CAST(ss.map_height AS REAL) AS map_height,
        ss.pick_sequence, ss.level_height, ss.max_weight, ss.slottable,
        CAST(NULLIF(TRIM(ss.temperture), '') AS REAL) AS temperature,
        CAST(NULLIF(ss.shelf_width, 0) AS REAL) AS width, CAST(NULLIF(ss.shelf_height, 0) AS REAL) AS height, CAST(NULLIF(ss.shelf_depth, 0) AS REAL) AS depth,
        f.id AS face_id, f.sku AS face_sku,
        (SELECT GROUP_CONCAT(DISTINCT l.sku) FROM lots l WHERE l.storage_id = ss.id AND l.status = 'STORED' AND l.active AND l.item_qty > 0) AS skus,
        COALESCE((SELECT SUM(l.item_qty) FROM lots l WHERE l.storage_id = ss.id AND l.status = 'STORED' AND l.active), 0) AS units,
        (SELECT COUNT(*) FROM work_tasks t WHERE t.active AND t.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')
            AND (t.from_storage_id = ss.id OR t.to_storage_id = ss.id)) AS busy,
        EXISTS (SELECT 1 FROM inventory_holds h WHERE h.scope_type = 'LOCATION' AND h.scope_id = ss.id AND h.status = 'ACTIVE' AND h.active) AS on_hold
    FROM storage_space ss LEFT JOIN pick_faces f ON f.storage_id = ss.id AND f.active
    WHERE ss.warehouse_id = ? AND ss.active
    ORDER BY ss.id";

const ITEMS: &str = "SELECT i.sku,
        CAST(NULLIF(COALESCE(u.width, i.default_uom_width), 0) AS REAL) AS width, CAST(NULLIF(COALESCE(u.height, i.default_uom_height), 0) AS REAL) AS height,
        CAST(NULLIF(COALESCE(u.depth, i.default_uom_depth), 0) AS REAL) AS depth, CAST(NULLIF(COALESCE(u.weight, i.default_uom_weight), 0) AS REAL) AS weight,
        CAST(i.temperture_min AS REAL) AS temperture_min, CAST(i.temperture_max AS REAL) AS temperture_max, COALESCE(i.hazmat, false) AS hazmat
    FROM items i LEFT JOIN item_uoms u ON u.item_id = i.id AND u.is_base AND u.active";

/// Everything a run looks at.
pub struct Floor {
    pub mode: &'static str,
    pub docks: Vec<(f64, f64)>,
    pub locs: Vec<Loc>,
    pub items: HashMap<String, Item>,
    /// sku → (pick lines, class)
    pub velocity: HashMap<String, (i64, String)>,
}

impl Floor {
    pub fn cost(&self, loc: &Loc, s: &SlotSettings) -> Option<f64> {
        base_cost(self.mode, loc.centre(), loc.pick_sequence, &self.docks).map(|b| ((b + golden_penalty(loc.level_height, s)) * 10.0).round() / 10.0)
    }
}

pub async fn floor(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Floor> {
    let docks: Vec<(f64, f64)> = query_as(
        "SELECT CAST(map_x AS REAL) + COALESCE(CAST(map_width AS REAL), 0) / 2, CAST(map_y AS REAL) + COALESCE(CAST(map_height AS REAL), 0) / 2 FROM docks
         WHERE warehouse_id = ? AND active AND direction IN ('OUTBOUND', 'BOTH') AND map_x IS NOT NULL AND map_y IS NOT NULL",
    )
    .bind(warehouse_id)
    .fetch_all(&mut *conn)
    .await?;
    let locs: Vec<Loc> = query_as(LOCATIONS).bind(warehouse_id).fetch_all(&mut *conn).await?;
    // MAP when there is a mapped outbound dock and mapped locations to measure from it
    let mode = if !docks.is_empty() && locs.iter().any(|l| l.map_x.is_some()) { cost_mode::MAP } else { cost_mode::SEQUENCE };
    let items: Vec<Item> = query_as(ITEMS).fetch_all(&mut *conn).await?;
    let velocity: Vec<(String, i64, String)> = query_as("SELECT sku, pick_lines, abc_class FROM item_velocity WHERE warehouse_id = ?").bind(warehouse_id).fetch_all(&mut *conn).await?;
    Ok(Floor {
        mode,
        docks,
        locs,
        items: items.into_iter().map(|i| (i.sku.clone(), i)).collect(),
        velocity: velocity.into_iter().map(|(s, p, c)| (s, (p, c))).collect(),
    })
}

/// A location's travel cost, as the UI shows it.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocationCost {
    pub storage_id: i64,
    pub name: String,
    pub storage_region: Option<String>,
    /// Distance to the nearest outbound dock (MAP) or pick sequence (SEQUENCE); null when unknown
    pub base: Option<f64>,
    pub golden_penalty: f64,
    /// base + goldenPenalty; null when the base is unknown
    pub cost: Option<f64>,
    pub level_height: Option<f64>,
    pub in_golden_zone: Option<bool>,
    pub max_weight: Option<f64>,
    pub slottable: bool,
    pub face_sku: Option<String>,
}

/// How much of what slotting needs is known.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub warehouse_id: i64,
    /// MAP or SEQUENCE
    pub cost_mode: String,
    pub settings: SlotSettings,
    pub locations: i64,
    pub locations_with_cost: i64,
    pub locations_with_height: i64,
    pub locations_with_size: i64,
    pub pick_faces: i64,
    /// Items stocked here, and how many of them have a unit size and weight
    pub items: i64,
    pub items_with_size: i64,
    pub items_with_weight: i64,
    /// Whether the warehouse has a velocity run (E1) to slot by
    pub has_velocity: bool,
    pub location_costs: Vec<LocationCost>,
}

pub async fn coverage(conn: &mut SqliteConnection, app: &AppState, warehouse_id: i64) -> FlowResult<Coverage> {
    let s = settings(app, warehouse_id);
    let f = floor(conn, warehouse_id).await?;
    let location_costs: Vec<LocationCost> = f
        .locs
        .iter()
        .map(|l| {
            let base = base_cost(f.mode, l.centre(), l.pick_sequence, &f.docks);
            let penalty = golden_penalty(l.level_height, &s);
            LocationCost {
                storage_id: l.id,
                name: l.name.clone(),
                storage_region: l.storage_region.clone(),
                base,
                golden_penalty: penalty,
                cost: f.cost(l, &s),
                level_height: l.level_height,
                in_golden_zone: in_golden_zone(l.level_height, &s),
                max_weight: l.max_weight,
                slottable: l.slottable,
                face_sku: l.face_sku.clone(),
            }
        })
        .collect();
    let stocked: HashSet<String> = f.locs.iter().flat_map(|l| l.sku_list()).chain(f.locs.iter().filter_map(|l| l.face_sku.clone())).collect();
    let items: Vec<&Item> = stocked.iter().filter_map(|s| f.items.get(s)).collect();
    Ok(Coverage {
        warehouse_id,
        cost_mode: f.mode.to_string(),
        locations: f.locs.len() as i64,
        locations_with_cost: location_costs.iter().filter(|c| c.cost.is_some()).count() as i64,
        locations_with_height: f.locs.iter().filter(|l| l.level_height.is_some()).count() as i64,
        locations_with_size: f.locs.iter().filter(|l| l.width.is_some() && l.height.is_some() && l.depth.is_some()).count() as i64,
        pick_faces: f.locs.iter().filter(|l| l.face_id.is_some()).count() as i64,
        items: items.len() as i64,
        items_with_size: items.iter().filter(|i| i.width.is_some() && i.height.is_some() && i.depth.is_some()).count() as i64,
        items_with_weight: items.iter().filter(|i| i.weight.is_some()).count() as i64,
        has_velocity: !f.velocity.is_empty(),
        settings: s,
        location_costs,
    })
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlottingRunDto {
    pub warehouse_id: i64,
    /// PICK_FACES (default) or ALL
    pub scope: Option<String>,
}

/// Makes a run: proposes moves and stores them as a DRAFT (earlier drafts of the warehouse are
/// discarded). Returns the run's id.
pub async fn create_run(conn: &mut SqliteConnection, app: &AppState, dto: &SlottingRunDto, user_id: i64) -> FlowResult<i64> {
    let scope = dto.scope.as_deref().map(|s| s.trim().to_ascii_uppercase()).unwrap_or_else(|| scope::PICK_FACES.into());
    if scope != scope::PICK_FACES && scope != scope::ALL {
        return Err(FlowError::Invalid("scope is PICK_FACES or ALL".into()));
    }
    let s = settings(app, dto.warehouse_id);
    let f = floor(conn, dto.warehouse_id).await?;
    if f.velocity.is_empty() {
        return Err(FlowError::Conflict("Run the ABC analysis first: slotting goes by velocity".into()));
    }
    let by_id: HashMap<i64, &Loc> = f.locs.iter().map(|l| (l.id, l)).collect();
    let pick_lines = |sku: &str| f.velocity.get(sku).map(|v| v.0).unwrap_or(0) as f64;
    // Slots: faces; for ALL also each location holding one SKU, which shares the SKU's picks
    // with its other such locations (none when the SKU has a face, which takes its picks)
    let faced: HashSet<&str> = f.locs.iter().filter_map(|l| l.face_sku.as_deref()).collect();
    let mut candidates: Vec<&Loc> = f.locs.iter().filter(|l| l.face_id.is_some()).collect();
    if scope == scope::ALL {
        candidates.extend(f.locs.iter().filter(|l| l.face_id.is_none() && l.sku_list().len() == 1));
    }
    let costed = candidates.iter().filter(|l| f.cost(l, &s).is_some()).count();
    if candidates.is_empty() {
        return Err(FlowError::Conflict(if scope == scope::PICK_FACES { "The warehouse has no pick faces to slot".into() } else { "Nothing is stored to slot".into() }));
    }
    let pct = costed as i64 * 100 / candidates.len() as i64;
    if pct < s.min_coverage_pct {
        return Err(FlowError::Conflict(format!(
            "Only {pct}% of the locations to slot have a travel cost ({}); at least {}% is needed (slotting_min_coverage_pct)",
            if f.mode == cost_mode::MAP { "a map position" } else { "a pick sequence" },
            s.min_coverage_pct
        )));
    }
    let reserve_count: HashMap<String, usize> = candidates.iter().filter(|l| l.face_id.is_none()).flat_map(|l| l.sku_list()).fold(HashMap::new(), |mut m, sku| {
        *m.entry(sku).or_default() += 1;
        m
    });
    let mut slots = Vec::new();
    for l in &candidates {
        // A location with live tasks, or holding other SKUs than its face's, is left as it is
        let Some(cost) = f.cost(l, &s) else { continue };
        if l.busy > 0 {
            continue;
        }
        let (sku, velocity) = match &l.face_sku {
            Some(sku) => {
                if l.sku_list().iter().any(|x| x != sku) {
                    continue;
                }
                (sku.clone(), pick_lines(sku))
            }
            None => {
                let sku = l.sku_list().remove(0);
                let v = if faced.contains(sku.as_str()) { 0.0 } else { pick_lines(&sku) / *reserve_count.get(&sku).unwrap_or(&1) as f64 };
                (sku, v)
            }
        };
        slots.push(Slot { storage_id: l.id, face_id: l.face_id, sku, velocity, cost, qty: l.units });
    }
    let empties: Vec<Target> = if scope == scope::ALL {
        f.locs
            .iter()
            .filter(|l| l.face_id.is_none() && l.units == 0 && l.busy == 0 && l.sku_list().is_empty())
            .filter_map(|l| f.cost(l, &s).map(|cost| Target { storage_id: l.id, cost }))
            .collect()
    } else {
        vec![]
    };
    let fits = |slot: &Slot, to: i64| match (f.items.get(&slot.sku), by_id.get(&to)) {
        (Some(item), Some(loc)) => unfit(item, slot.qty, loc, &s).is_none(),
        _ => false,
    };
    let proposals = plan(&slots, &empties, fits, &s);

    // Before and after
    let class = |sku: &str| f.velocity.get(sku).map(|v| v.1.as_str()).unwrap_or("N");
    let height = |id: i64| by_id.get(&id).and_then(|l| l.level_height);
    let mut after: Vec<(f64, f64, i64)> = slots.iter().map(|x| (x.velocity, x.cost, x.storage_id)).collect();
    for p in &proposals {
        match p {
            Proposal::Swap { a, b, .. } => {
                after[*a] = (slots[*a].velocity, slots[*b].cost, slots[*b].storage_id);
                after[*b] = (slots[*b].velocity, slots[*a].cost, slots[*a].storage_id);
            }
            Proposal::Move { a, to, to_cost, .. } => after[*a] = (slots[*a].velocity, *to_cost, *to),
        }
    }
    let golden = |at: &[(f64, f64, i64)]| {
        golden_share(&at.iter().zip(slots.iter()).filter(|(_, x)| class(&x.sku) == "A").map(|(p, _)| (p.0, in_golden_zone(height(p.2), &s))).collect::<Vec<_>>())
    };
    let before_slots: Vec<(f64, f64, i64)> = slots.iter().map(|x| (x.velocity, x.cost, x.storage_id)).collect();
    let moves: i64 = proposals.iter().map(|p| p.moves()).sum();
    let saving: f64 = proposals.iter().map(|p| p.saving()).sum();
    let run_id = {
        query("UPDATE slotting_runs SET status = 'DISCARDED', note = 'Replaced by a newer run' WHERE warehouse_id = ? AND status = 'DRAFT'")
            .bind(dto.warehouse_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_scalar::<_, i64>(
            "INSERT INTO slotting_runs (warehouse_id, scope, cost_mode, settings, moves, expected_saving, cost_before, cost_after, golden_a_before, golden_a_after, created_by)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        )
        .bind(dto.warehouse_id)
        .bind(&scope)
        .bind(f.mode)
        .bind(serde_json::to_string(&s).unwrap_or_default())
        .bind(moves)
        .bind((saving * 10.0).round() / 10.0)
        .bind(weighted_cost(&before_slots.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>()))
        .bind(weighted_cost(&after.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>()))
        .bind(golden(&before_slots))
        .bind(golden(&after))
        .bind(user_id)
        .fetch_one(&mut *conn)
        .await?
        
    };
    let name = |id: i64| by_id.get(&id).map(|l| l.name.clone()).unwrap_or_default();
    let who = |x: &Slot| format!("{} ({}, {} picks)", x.sku, class(&x.sku), x.velocity);
    for p in &proposals {
        match p {
            Proposal::Swap { a, b, saving } => {
                let (x, y) = (&slots[*a], &slots[*b]);
                let ma = insert_move(conn, run_id, x, y.storage_id, y.cost, *saving, &format!("{} moves from {} to {}, travel {} → {}; {} takes its place", who(x), name(x.storage_id), name(y.storage_id), x.cost, y.cost, y.sku)).await?;
                let mb = insert_move(conn, run_id, y, x.storage_id, x.cost, 0.0, &format!("{} trades places with the faster {}", who(y), x.sku)).await?;
                query("UPDATE slotting_moves SET swap_with_move_id = CASE id WHEN ? THEN ? ELSE ? END WHERE id IN (?, ?)")
                    .bind(ma)
                    .bind(mb)
                    .bind(ma)
                    .bind(ma)
                    .bind(mb)
                    .execute(&mut *conn)
                    .await?;
            }
            Proposal::Move { a, to, to_cost, saving } => {
                let x = &slots[*a];
                insert_move(conn, run_id, x, *to, *to_cost, *saving, &format!("{} moves from {} to the empty {}, travel {} → {}", who(x), name(x.storage_id), name(*to), x.cost, to_cost)).await?;
            }
        }
    }
    Ok(run_id)
}

async fn insert_move(conn: &mut SqliteConnection, run_id: i64, x: &Slot, to: i64, to_cost: f64, saving: f64, reason: &str) -> FlowResult<i64> {
    Ok(sqlx::query_scalar::<_, i64>(
        "INSERT INTO slotting_moves (run_id, sku, face_id, from_storage_id, to_storage_id, qty, velocity, from_cost, to_cost, travel_saving, reason)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(run_id)
    .bind(&x.sku)
    .bind(x.face_id)
    .bind(x.storage_id)
    .bind(to)
    .bind(x.qty)
    .bind(x.velocity)
    .bind(x.cost)
    .bind(to_cost)
    .bind((saving * 10.0).round() / 10.0)
    .bind(reason)
    .fetch_one(&mut *conn)
    .await?
    )
}

/// A proposed (or done) move.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlottingMove {
    pub id: i64,
    pub run_id: i64,
    pub sku: String,
    pub item_name: Option<String>,
    pub abc_class: Option<String>,
    pub face_id: Option<i64>,
    pub from_storage_id: i64,
    pub from_name: String,
    pub to_storage_id: i64,
    pub to_name: String,
    pub swap_with_move_id: Option<i64>,
    /// The temporary location a swap goes through
    pub via_storage_id: Option<i64>,
    pub via_name: Option<String>,
    pub qty: i64,
    /// Pick lines in the velocity window
    pub velocity: f64,
    pub from_cost: f64,
    pub to_cost: f64,
    /// Picks × travel saved over a velocity window (on the faster of a swap pair)
    pub travel_saving: f64,
    pub reason: String,
    /// PROPOSED, ACCEPTED, REJECTED, TASKED, DONE or SKIPPED
    pub status: String,
    pub phase: Option<String>,
    pub skip_reason: Option<String>,
    /// Its MOVE tasks still to do
    pub open_tasks: i64,
    pub done_tasks: i64,
}

/// A slotting run.
#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SlottingRun {
    pub id: i64,
    pub warehouse_id: i64,
    /// PICK_FACES or ALL
    pub scope: String,
    /// DRAFT, APPLIED or DISCARDED
    pub status: String,
    /// MAP or SEQUENCE
    pub cost_mode: String,
    pub moves: i64,
    pub expected_saving: f64,
    /// Average travel cost per pick, weighted by velocity
    pub cost_before: Option<f64>,
    /// … if every proposed move is made
    pub cost_after: Option<f64>,
    /// % of A picks from golden zone locations
    pub golden_a_before: Option<f64>,
    pub golden_a_after: Option<f64>,
    pub note: Option<String>,
    pub created_by_name: Option<String>,
    pub created_at: String,
    pub applied_at: Option<String>,
    pub moves_done: i64,
    pub moves_tasked: i64,
    #[sqlx(skip)]
    pub settings: Option<SlotSettings>,
    #[sqlx(skip)]
    pub proposed: Vec<SlottingMove>,
}

const RUN_SELECT: &str = "SELECT r.id, r.warehouse_id, r.scope, r.status, r.cost_mode, r.moves, r.expected_saving, r.cost_before, r.cost_after,
        r.golden_a_before, r.golden_a_after, r.note, u.first_name || ' ' || u.last_name AS created_by_name,
        strftime('%Y-%m-%dT%H:%M:%SZ', r.created_at) AS created_at, strftime('%Y-%m-%dT%H:%M:%SZ', r.applied_at) AS applied_at,
        (SELECT COUNT(*) FROM slotting_moves m WHERE m.run_id = r.id AND m.status = 'DONE') AS moves_done,
        (SELECT COUNT(*) FROM slotting_moves m WHERE m.run_id = r.id AND m.status IN ('ACCEPTED', 'TASKED')) AS moves_tasked
    FROM slotting_runs r LEFT JOIN users u ON u.id = r.created_by";

const MOVE_SELECT: &str = "SELECT m.id, m.run_id, m.sku, i.name AS item_name, v.abc_class, m.face_id, m.from_storage_id, f.name AS from_name,
        m.to_storage_id, t.name AS to_name, m.swap_with_move_id, m.via_storage_id, via.name AS via_name, m.qty, m.velocity, m.from_cost, m.to_cost,
        m.travel_saving, m.reason, m.status, m.phase, m.skip_reason,
        (SELECT COUNT(*) FROM work_tasks w WHERE w.ref_type = 'SLOTTING_MOVE' AND w.ref_id = m.id AND w.active AND w.status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')) AS open_tasks,
        (SELECT COUNT(*) FROM work_tasks w WHERE w.ref_type = 'SLOTTING_MOVE' AND w.ref_id = m.id AND w.active AND w.status = 'DONE') AS done_tasks
    FROM slotting_moves m JOIN slotting_runs r ON r.id = m.run_id
    JOIN storage_space f ON f.id = m.from_storage_id JOIN storage_space t ON t.id = m.to_storage_id
    LEFT JOIN storage_space via ON via.id = m.via_storage_id
    LEFT JOIN items i ON i.sku = m.sku LEFT JOIN item_velocity v ON v.warehouse_id = r.warehouse_id AND v.sku = m.sku";

pub async fn find_run(conn: &mut SqliteConnection, id: i64) -> FlowResult<SlottingRun> {
    let mut run: SlottingRun = query_as(sqlx::AssertSqlSafe(format!("{RUN_SELECT} WHERE r.id = ?")))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Slotting run {id}")))?;
    let settings: String = query_scalar("SELECT settings FROM slotting_runs WHERE id = ?").bind(id).fetch_one(&mut *conn).await?;
    run.settings = serde_json::from_str(&settings).ok();
    run.proposed = query_as(sqlx::AssertSqlSafe(format!("{MOVE_SELECT} WHERE m.run_id = ? ORDER BY m.travel_saving DESC, m.id")))
        .bind(id)
        .fetch_all(&mut *conn)
        .await?;
    Ok(run)
}

pub async fn find_runs(conn: &mut SqliteConnection, warehouse_id: i64) -> FlowResult<Vec<SlottingRun>> {
    Ok(query_as(sqlx::AssertSqlSafe(format!("{RUN_SELECT} WHERE r.warehouse_id = ? ORDER BY r.id DESC LIMIT 100")))
        .bind(warehouse_id)
        .fetch_all(&mut *conn)
        .await?)
}

/// Discards a draft.
pub async fn discard(conn: &mut SqliteConnection, id: i64) -> FlowResult<()> {
    let status: Option<String> = query_scalar("SELECT status FROM slotting_runs WHERE id = ?").bind(id).fetch_optional(&mut *conn).await?;
    match status.as_deref() {
        None => Err(FlowError::NotFound(format!("Slotting run {id}"))),
        Some("DRAFT") => {
            query("UPDATE slotting_runs SET status = 'DISCARDED' WHERE id = ?").bind(id).execute(&mut *conn).await?;
            query("UPDATE slotting_moves SET status = 'REJECTED' WHERE run_id = ? AND status = 'PROPOSED'").bind(id).execute(&mut *conn).await?;
            Ok(())
        }
        Some(s) => Err(FlowError::Conflict(format!("Slotting run {id} is {s}"))),
    }
}

#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplyDto {
    /// The moves accepted; the rest are rejected. Accepting one of a swap pair accepts both.
    pub move_ids: Vec<i64>,
}

#[derive(Debug, Clone, FromRow)]
struct MoveRow {
    id: i64,
    run_id: i64,
    sku: String,
    face_id: Option<i64>,
    from_storage_id: i64,
    to_storage_id: i64,
    swap_with_move_id: Option<i64>,
    via_storage_id: Option<i64>,
    qty: i64,
    status: String,
    phase: Option<String>,
}

async fn move_row(conn: &mut SqliteConnection, id: i64) -> FlowResult<MoveRow> {
    query_as("SELECT id, run_id, sku, face_id, from_storage_id, to_storage_id, swap_with_move_id, via_storage_id, qty, status, phase FROM slotting_moves WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| FlowError::NotFound(format!("Slotting move {id}")))
}

async fn skip(conn: &mut SqliteConnection, ids: &[i64], reason: &str) -> FlowResult<()> {
    for id in ids {
        query("UPDATE slotting_moves SET status = 'SKIPPED', skip_reason = ? WHERE id = ?").bind(reason).bind(id).execute(&mut *conn).await?;
    }
    Ok(())
}

/// Why a move's stock can't go now, or None: its SKU's stock at `from` changed since the run,
/// it is held or has tasks on it, or other stock now sits in `to` (`partner` is the SKU expected
/// there for a swap).
async fn stale(conn: &mut SqliteConnection, m: &MoveRow, partner: Option<&str>) -> FlowResult<Option<String>> {
    let lots: Vec<(i64, String, i64)> = query_as("SELECT id, sku, item_qty FROM lots WHERE storage_id = ? AND status = 'STORED' AND active AND item_qty > 0")
        .bind(m.from_storage_id)
        .fetch_all(&mut *conn)
        .await?;
    let qty: i64 = lots.iter().filter(|l| l.1 == m.sku).map(|l| l.2).sum();
    if qty != m.qty {
        return Ok(Some(format!("{} at the location changed from {} to {qty} since the run", m.sku, m.qty)));
    }
    if lots.iter().any(|l| l.1 != m.sku) {
        return Ok(Some("other stock is now in the location".into()));
    }
    let ids: Vec<i64> = lots.iter().map(|l| l.0).collect();
    if let Some((_, reasons)) = crate::quality::service::held_reasons(conn, &ids).await?.into_iter().find(|(_, r)| !r.is_empty()) {
        return Ok(Some(format!("{} stock is on hold ({})", m.sku, reasons.join(", "))));
    }
    for id in &ids {
        if crate::moves::service::reserved_qty(conn, *id, None).await? > 0 {
            return Ok(Some(format!("{} stock there is allocated or has tasks", m.sku)));
        }
    }
    if crate::quality::service::location_held(conn, m.to_storage_id).await? {
        return Ok(Some("the destination is on hold".into()));
    }
    let at_to: Vec<String> = query_scalar("SELECT DISTINCT sku FROM lots WHERE storage_id = ? AND status = 'STORED' AND active AND item_qty > 0")
        .bind(m.to_storage_id)
        .fetch_all(&mut *conn)
        .await?;
    if at_to.iter().any(|s| Some(s.as_str()) != partner) {
        return Ok(Some("other stock is now in the destination".into()));
    }
    Ok(None)
}

/// Accepts the given moves, rejects the rest, and makes the first MOVE tasks of each accepted
/// move whose stock hasn't changed (the others are skipped with the reason).
pub async fn apply(conn: &mut SqliteConnection, app: &AppState, id: i64, dto: &ApplyDto, user: &crate::auth::jwt_auth::AuthenticatedUser) -> FlowResult<()> {
    let run = find_run(conn, id).await?;
    if run.status != "DRAFT" {
        return Err(FlowError::Conflict(format!("Slotting run {id} is {}", run.status)));
    }
    let mut accepted: HashSet<i64> = HashSet::new();
    for mid in &dto.move_ids {
        let Some(m) = run.proposed.iter().find(|m| m.id == *mid) else {
            return Err(FlowError::Invalid(format!("Move {mid} is not part of run {id}")));
        };
        accepted.insert(m.id);
        accepted.extend(m.swap_with_move_id);
    }
    if accepted.is_empty() {
        return Err(FlowError::Invalid("Accept at least one move (or discard the run)".into()));
    }
    for m in &run.proposed {
        query("UPDATE slotting_moves SET status = ? WHERE id = ?").bind(if accepted.contains(&m.id) { "ACCEPTED" } else { "REJECTED" }).bind(m.id).execute(&mut *conn).await?;
    }
    query("UPDATE slotting_runs SET status = 'APPLIED', applied_by = ?, applied_at = CURRENT_TIMESTAMP WHERE id = ?").bind(user.user_id).bind(id).execute(&mut *conn).await?;
    let s = settings(app, run.warehouse_id);
    let mut taken_temps: HashSet<i64> = HashSet::new();
    // Faster first: the move with the saving leads a swap pair
    for pm in run.proposed.iter().filter(|m| accepted.contains(&m.id) && m.travel_saving > 0.0) {
        let m = move_row(conn, pm.id).await?;
        let partner = match m.swap_with_move_id {
            Some(p) => Some(move_row(conn, p).await?),
            None => None,
        };
        let mut reason = stale(conn, &m, partner.as_ref().map(|p| p.sku.as_str())).await?;
        if reason.is_none()
            && let Some(p) = &partner
        {
            reason = stale(conn, p, Some(&m.sku)).await?.map(|r| format!("{}: {r}", p.sku));
        }
        let pair: Vec<i64> = std::iter::once(m.id).chain(partner.as_ref().map(|p| p.id)).collect();
        if let Some(r) = reason {
            skip(conn, &pair, &r).await?;
            continue;
        }
        match partner {
            None => {
                query("UPDATE slotting_moves SET status = 'TASKED', phase = 'DIRECT' WHERE id = ?").bind(m.id).execute(&mut *conn).await?;
                make_tasks(conn, &m, m.from_storage_id, m.to_storage_id, user.user_id).await?;
            }
            Some(_) => {
                let Some(temp) = temp_location(conn, &s, run.warehouse_id, &m, &taken_temps).await? else {
                    skip(conn, &pair, "no empty location to swap through").await?;
                    continue;
                };
                taken_temps.insert(temp);
                query("UPDATE slotting_moves SET status = 'TASKED', phase = 'TO_TEMP', via_storage_id = ? WHERE id = ?").bind(temp).bind(m.id).execute(&mut *conn).await?;
                make_tasks(conn, &m, m.from_storage_id, temp, user.user_id).await?;
            }
        }
        advance(conn, m.id, user.user_id).await?;
    }
    Ok(())
}

/// The empty location (not a face, not busy, fitting the SKU) nearest in travel cost to where
/// the swap starts.
async fn temp_location(conn: &mut SqliteConnection, s: &SlotSettings, warehouse_id: i64, m: &MoveRow, taken: &HashSet<i64>) -> FlowResult<Option<i64>> {
    let f = floor(conn, warehouse_id).await?;
    let Some(item) = f.items.get(&m.sku) else { return Ok(None) };
    let from_cost = f.locs.iter().find(|l| l.id == m.from_storage_id).and_then(|l| f.cost(l, s)).unwrap_or(0.0);
    let targeted: Vec<i64> = query_scalar(
        "SELECT to_storage_id FROM slotting_moves WHERE status IN ('ACCEPTED', 'TASKED') UNION SELECT via_storage_id FROM slotting_moves WHERE status = 'TASKED' AND via_storage_id IS NOT NULL",
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut best: Option<(f64, i64)> = None;
    for l in &f.locs {
        if l.face_id.is_some() || l.units > 0 || l.busy > 0 || taken.contains(&l.id) || targeted.contains(&l.id) || l.id == m.from_storage_id || l.id == m.to_storage_id {
            continue;
        }
        if unfit(item, m.qty, l, s).is_some() {
            continue;
        }
        let d = f.cost(l, s).map(|c| (c - from_cost).abs()).unwrap_or(f64::MAX / 2.0);
        if best.is_none_or(|b| d < b.0) {
            best = Some((d, l.id));
        }
    }
    Ok(best.map(|b| b.1))
}

/// MOVE tasks for the SKU's stored lots in `from`, to `to`.
async fn make_tasks(conn: &mut SqliteConnection, m: &MoveRow, from: i64, to: i64, user_id: i64) -> FlowResult<i64> {
    let lots: Vec<i64> = query_scalar("SELECT id FROM lots WHERE storage_id = ? AND sku = ? AND status = 'STORED' AND active AND item_qty > 0 ORDER BY id")
        .bind(from)
        .bind(&m.sku)
        .fetch_all(&mut *conn)
        .await?;
    for lot in &lots {
        let dto = crate::moves::service::MoveTaskDto {
            lot_id: Some(*lot),
            to_storage_id: Some(to),
            priority: Some(4),
            note: Some(format!("Slotting run {}: {}", m.run_id, m.sku)),
            ..Default::default()
        };
        crate::moves::service::create_task(conn, crate::moves::service::task_kind::MOVE, &dto, (Some(TASK_REF), Some(m.id)), user_id).await?;
    }
    Ok(lots.len() as i64)
}

async fn live_tasks(conn: &mut SqliteConnection, move_id: i64) -> FlowResult<i64> {
    Ok(query_scalar("SELECT COUNT(*) FROM work_tasks WHERE ref_type = ? AND ref_id = ? AND active AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')")
        .bind(TASK_REF)
        .bind(move_id)
        .fetch_one(&mut *conn)
        .await?)
}

async fn face_to(conn: &mut SqliteConnection, m: &MoveRow, storage_id: i64, user_id: i64) -> FlowResult<()> {
    if let Some(face) = m.face_id {
        query("UPDATE pick_faces SET storage_id = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND active")
            .bind(storage_id)
            .bind(user_id)
            .bind(face)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// Moves a slotting move on once its tasks are done: the face follows the stock, and a swap's
/// next leg gets its tasks. Called when one of its MOVE tasks is confirmed.
pub async fn advance(conn: &mut SqliteConnection, move_id: i64, user_id: i64) -> FlowResult<()> {
    let mut id = move_id;
    // Each pass finishes a leg; a leg with no stock to move finishes at once
    for _ in 0..6 {
        if live_tasks(conn, id).await? > 0 {
            return Ok(());
        }
        let m = move_row(conn, id).await?;
        if m.status != "TASKED" {
            return Ok(());
        }
        match m.phase.as_deref() {
            Some("DIRECT") | Some("FROM_TEMP") => {
                face_to(conn, &m, m.to_storage_id, user_id).await?;
                query("UPDATE slotting_moves SET status = 'DONE', phase = NULL, done_at = CURRENT_TIMESTAMP WHERE id = ?").bind(m.id).execute(&mut *conn).await?;
                return Ok(());
            }
            Some("TO_TEMP") => {
                // Out of the way: the face goes with it; the other SKU comes in
                let via = m.via_storage_id.unwrap_or(m.from_storage_id);
                face_to(conn, &m, via, user_id).await?;
                query("UPDATE slotting_moves SET phase = 'WAITING' WHERE id = ?").bind(m.id).execute(&mut *conn).await?;
                let Some(pid) = m.swap_with_move_id else { return Ok(()) };
                let p = move_row(conn, pid).await?;
                query("UPDATE slotting_moves SET status = 'TASKED', phase = 'SWAP_IN' WHERE id = ?").bind(p.id).execute(&mut *conn).await?;
                make_tasks(conn, &p, p.from_storage_id, p.to_storage_id, user_id).await?;
                id = p.id;
            }
            Some("SWAP_IN") => {
                face_to(conn, &m, m.to_storage_id, user_id).await?;
                query("UPDATE slotting_moves SET status = 'DONE', phase = NULL, done_at = CURRENT_TIMESTAMP WHERE id = ?").bind(m.id).execute(&mut *conn).await?;
                let Some(pid) = m.swap_with_move_id else { return Ok(()) };
                let p = move_row(conn, pid).await?;
                let via = p.via_storage_id.unwrap_or(p.from_storage_id);
                query("UPDATE slotting_moves SET phase = 'FROM_TEMP' WHERE id = ?").bind(p.id).execute(&mut *conn).await?;
                make_tasks(conn, &p, via, p.to_storage_id, user_id).await?;
                id = p.id;
            }
            _ => return Ok(()),
        }
    }
    Ok(())
}

/// A MOVE task of the move was cancelled: the move (and the rest of its swap) stops where it
/// is, skipped with the reason; stock already moved stays where it went.
pub async fn task_cancelled(conn: &mut SqliteConnection, move_id: i64, task_id: i64) -> FlowResult<()> {
    let m = move_row(conn, move_id).await?;
    let reason = format!("Move task {task_id} was cancelled");
    for id in std::iter::once(m.id).chain(m.swap_with_move_id) {
        query("UPDATE slotting_moves SET status = 'SKIPPED', skip_reason = ?, phase = NULL WHERE id = ? AND status IN ('ACCEPTED', 'TASKED')")
            .bind(&reason)
            .bind(id)
            .execute(&mut *conn)
            .await?;
        query("UPDATE work_tasks SET status = 'CANCELLED', finished_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
               WHERE ref_type = ? AND ref_id = ? AND active AND status IN ('OPEN', 'ASSIGNED')")
            .bind(TASK_REF)
            .bind(id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// Location attributes slotting uses, set in bulk.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocationAttributesDto {
    pub warehouse_id: i64,
    /// CSV with a header: `location` (name or scan code) and any of `level_height`, `max_weight`,
    /// `slottable` (true/false), `pick_sequence`. An empty cell clears the value.
    pub csv: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AttributesImportResult {
    pub updated: i64,
    /// Line numbers and what was wrong; nothing is changed when there are any
    pub errors: Vec<String>,
}

/// Sets location attributes from CSV; all or nothing.
pub async fn import_attributes(conn: &mut SqliteConnection, dto: &LocationAttributesDto, user_id: i64) -> FlowResult<AttributesImportResult> {
    let mut lines = dto.csv.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<String> = lines.next().unwrap_or("").split(',').map(|h| h.trim().trim_matches('"').to_ascii_lowercase()).collect();
    let col = |name: &str| header.iter().position(|h| h == name);
    let Some(loc_col) = col("location") else {
        return Err(FlowError::Invalid("The first line must be a header with a location column".into()));
    };
    let columns: Vec<(&str, usize)> = ["level_height", "max_weight", "slottable", "pick_sequence"].into_iter().filter_map(|c| col(c).map(|i| (c, i))).collect();
    if columns.is_empty() {
        return Err(FlowError::Invalid("Give at least one of level_height, max_weight, slottable, pick_sequence".into()));
    }
    let mut errors = Vec::new();
    let mut updates: Vec<(i64, Vec<(&str, Option<String>)>)> = Vec::new();
    for (n, line) in lines.enumerate() {
        let line_no = n + 2;
        let cells: Vec<&str> = line.split(',').map(|c| c.trim().trim_matches('"')).collect();
        let name = cells.get(loc_col).copied().unwrap_or("");
        let id: Option<i64> = query_scalar("SELECT id FROM storage_space WHERE warehouse_id = ? AND active AND (name = ? OR scan_code = ?) ORDER BY name = ? DESC LIMIT 1")
            .bind(dto.warehouse_id)
            .bind(name)
            .bind(name)
            .bind(name)
            .fetch_optional(&mut *conn)
            .await?;
        let Some(id) = id else {
            errors.push(format!("line {line_no}: no location {name}"));
            continue;
        };
        let mut sets = Vec::new();
        for (c, i) in &columns {
            let v = cells.get(*i).copied().unwrap_or("").to_string();
            let value = if v.is_empty() {
                None
            } else if *c == "slottable" {
                match v.to_ascii_lowercase().as_str() {
                    "true" | "yes" | "1" => Some("1".to_string()),
                    "false" | "no" | "0" => Some("0".to_string()),
                    _ => {
                        errors.push(format!("line {line_no}: slottable is true or false"));
                        continue;
                    }
                }
            } else if v.parse::<f64>().is_ok_and(|x| x >= 0.0) && (*c != "pick_sequence" || v.parse::<i64>().is_ok()) {
                Some(v)
            } else {
                errors.push(format!("line {line_no}: {c} must be a number at least 0"));
                continue;
            };
            if *c == "slottable" && value.is_none() {
                sets.push((*c, Some("1".to_string())));
            } else {
                sets.push((*c, value));
            }
        }
        updates.push((id, sets));
    }
    if !errors.is_empty() {
        return Ok(AttributesImportResult { updated: 0, errors });
    }
    for (id, sets) in &updates {
        for (c, v) in sets {
            query(sqlx::AssertSqlSafe(format!("UPDATE storage_space SET {c} = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"))).bind(v).bind(user_id).bind(id).execute(&mut *conn).await?;
        }
    }
    Ok(AttributesImportResult { updated: updates.len() as i64, errors })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s() -> SlotSettings {
        SlotSettings { golden_zone_min: 24.0, golden_zone_max: 60.0, golden_zone_weight: 2.0, max_moves: 50, min_saving: 1.0, heavy_item_weight: 50.0, min_coverage_pct: 50 }
    }

    #[test]
    fn travel_cost_from_the_map_or_the_sequence_with_the_golden_zone() {
        let docks = [(0.0, 0.0), (100.0, 0.0)];
        assert_eq!(base_cost(cost_mode::MAP, Some((90.0, 40.0)), Some(1), &docks), Some(41.2));
        assert_eq!(base_cost(cost_mode::MAP, None, Some(1), &docks), None, "unmapped: unknown, not zero");
        assert_eq!(base_cost(cost_mode::SEQUENCE, Some((1.0, 1.0)), Some(7), &docks), Some(7.0));
        assert_eq!(base_cost(cost_mode::SEQUENCE, None, None, &docks), None);
        assert_eq!(golden_penalty(Some(30.0), &s()), 0.0);
        assert_eq!(golden_penalty(Some(4.0), &s()), 40.0);
        assert_eq!(golden_penalty(Some(72.0), &s()), 24.0);
        assert_eq!(golden_penalty(None, &s()), 0.0);
        assert_eq!(in_golden_zone(Some(60.0), &s()), Some(true));
    }

    #[test]
    fn fit_refuses_size_weight_temperature_hazmat_and_special_locations() {
        let loc = Loc { name: "L".into(), slottable: true, width: Some(10.0), height: Some(10.0), depth: Some(20.0), max_weight: Some(100.0), level_height: Some(30.0), ..Default::default() };
        let item = Item { sku: "S".into(), width: Some(20.0), height: Some(5.0), depth: Some(5.0), weight: Some(10.0), ..Default::default() };
        assert_eq!(unfit(&item, 10, &loc, &s()), None, "turned to fit, 100 of 100");
        assert!(unfit(&item, 11, &loc, &s()).unwrap().contains("weigh"));
        assert!(unfit(&Item { depth: Some(21.0), ..item.clone() }, 1, &loc, &s()).unwrap().contains("too big"));
        assert!(unfit(&item, 1, &Loc { slottable: false, ..loc.clone() }, &s()).unwrap().contains("not for slotting"));
        assert!(unfit(&item, 1, &Loc { on_hold: true, ..loc.clone() }, &s()).unwrap().contains("on hold"));
        assert!(unfit(&item, 1, &Loc { space_type: Some("QUARANTINE".into()), ..loc.clone() }, &s()).unwrap().contains("QUARANTINE"));
        let cold = Item { temperture_min: Some(0.0), temperture_max: Some(4.0), ..item.clone() };
        assert!(unfit(&cold, 1, &loc, &s()).unwrap().contains("has none"));
        assert_eq!(unfit(&cold, 1, &Loc { temperature: Some(2.0), ..loc.clone() }, &s()), None);
        let hazmat = Item { hazmat: true, ..item.clone() };
        assert!(unfit(&hazmat, 1, &loc, &s()).unwrap().contains("golden zone"));
        assert!(unfit(&hazmat, 1, &Loc { level_height: Some(4.0), temperature: Some(2.0), ..loc.clone() }, &s()).unwrap().contains("temperature-controlled"));
        assert_eq!(unfit(&hazmat, 1, &Loc { level_height: Some(4.0), ..loc.clone() }, &s()), None);
        let heavy = Item { weight: Some(60.0), ..item.clone() };
        assert!(unfit(&heavy, 1, &Loc { level_height: Some(80.0), max_weight: None, ..loc.clone() }, &s()).unwrap().contains("heavy"));
        assert_eq!(unfit(&heavy, 1, &Loc { max_weight: None, ..loc.clone() }, &s()), None);
    }

    fn slot(id: i64, sku: &str, v: f64, cost: f64) -> Slot {
        Slot { storage_id: id, face_id: Some(id), sku: sku.into(), velocity: v, cost, qty: 1 }
    }

    #[test]
    fn the_fastest_take_the_cheapest_places_they_fit_within_the_limits() {
        // F (fast) is far, S (slow) near; M is in between
        let slots = vec![slot(1, "S", 1.0, 10.0), slot(2, "M", 5.0, 50.0), slot(3, "F", 10.0, 100.0)];
        let all = plan(&slots, &[], |_, _| true, &s());
        assert_eq!(all, vec![Proposal::Swap { a: 2, b: 0, saving: 810.0 }], "F and S trade; M has nothing slower nearer left");
        // F can't go to 1: it takes 2's place instead, and S stays
        let p = plan(&slots, &[], |x, to| !(x.sku == "F" && to == 1), &s());
        assert_eq!(p, vec![Proposal::Swap { a: 2, b: 1, saving: 250.0 }]);
        // An empty place nearer still is better
        let p = plan(&slots, &[Target { storage_id: 9, cost: 1.0 }], |_, _| true, &s());
        assert_eq!(p[0], Proposal::Move { a: 2, to: 9, to_cost: 1.0, saving: 990.0 });
        assert_eq!(p[1], Proposal::Swap { a: 1, b: 0, saving: 160.0 });
        // Limits: one move at most leaves no room for a swap; a high minimum saving drops it
        assert!(plan(&slots, &[], |_, _| true, &SlotSettings { max_moves: 1, ..s() }).is_empty());
        assert!(plan(&slots, &[], |_, _| true, &SlotSettings { min_saving: 1000.0, ..s() }).is_empty());
        // Nothing moves for SKUs without picks
        assert!(plan(&[slot(1, "S", 0.0, 10.0), slot(2, "T", 0.0, 50.0)], &[], |_, _| true, &s()).is_empty());
    }
}
