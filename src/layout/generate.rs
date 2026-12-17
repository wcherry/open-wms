//! Storage locations from a plan: each rack run, shelf unit and floor block makes one location per
//! slot, and each lane or quarantine area one location. Nothing here touches the database, so
//! the check, the diff and publishing all generate the same slots.

use std::collections::HashMap;

use super::model::{display_name, mm_to_inches, Kind, LayoutObject, Props};

/// Most locations one object may make, and a whole layout.
pub const MAX_SLOTS_PER_OBJECT: usize = 20_000;
pub const MAX_SLOTS_PER_LAYOUT: usize = 100_000;

/// A rectangle on the floor, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Rect {
    pub fn right(&self) -> i64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i64 {
        self.y + self.h
    }
    /// Whether the two share any area (touching edges don't count).
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }
    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64 && x <= self.right() as f64 && y >= self.y as f64 && y <= self.bottom() as f64
    }
    pub fn centre(&self) -> (f64, f64) {
        (self.x as f64 + self.w as f64 / 2.0, self.y as f64 + self.h as f64 / 2.0)
    }
}

/// The object's footprint on the floor: at 90° and 270° its width and depth swap.
pub fn footprint(object: &LayoutObject) -> Rect {
    let (w, h) = if object.rotation % 180 == 0 { (object.width, object.depth) } else { (object.depth, object.width) };
    Rect { x: object.x, y: object.y, w, h }
}

/// A point in the object's own frame (u along its width from its start, v along its depth from
/// its back) to the floor. Rotation is clockwise, so at 90° the front faces left.
pub fn to_floor(object: &LayoutObject, u: f64, v: f64) -> (f64, f64) {
    let (x, y) = (object.x as f64, object.y as f64);
    let (w, d) = (object.width as f64, object.depth as f64);
    match object.rotation {
        90 => (x + d - v, y + u),
        180 => (x + w - u, y + d - v),
        270 => (x + v, y + w - u),
        _ => (x + u, y + v),
    }
}

/// A rectangle in the object's own frame to the floor.
fn rect_to_floor(object: &LayoutObject, u: f64, v: f64, du: f64, dv: f64) -> Rect {
    let (ax, ay) = to_floor(object, u, v);
    let (bx, by) = to_floor(object, u + du, v + dv);
    let (x0, x1) = (ax.min(bx), ax.max(bx));
    let (y0, y1) = (ay.min(by), ay.max(by));
    Rect { x: x0.round() as i64, y: y0.round() as i64, w: (x1 - x0).round() as i64, h: (y1 - y0).round() as i64 }
}

/// One location a layout makes.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub object_key: String,
    pub bay: i64,
    pub level: i64,
    pub position: i64,
    pub name: String,
    pub scan_code: String,
    pub region: Option<String>,
    pub space_type: &'static str,
    pub capacity: i64,
    pub capacity_type: &'static str,
    /// Inches, like hand-made locations
    pub shelf_width: f32,
    pub shelf_depth: f32,
    pub shelf_height: f32,
    pub temperature: Option<f64>,
    /// Millimetres on the floor; z from the floor to the bottom of the level
    pub pos_x: i64,
    pub pos_y: i64,
    pub pos_z: i64,
    pub access_x: i64,
    pub access_y: i64,
    /// For the old floor map, in inches
    pub map: Rect,
}

/// The values a naming template can use.
#[derive(Debug, Clone, Default)]
pub struct NameParts {
    pub name: String,
    pub aisle: String,
    pub bay: i64,
    pub level: i64,
    pub position: i64,
    pub side: String,
    pub row: i64,
    pub col: i64,
}

/// A, B, … Z, AA, AB, …
pub fn letters(n: i64) -> String {
    let mut n = n.max(1);
    let mut out = Vec::new();
    while n > 0 {
        let r = ((n - 1) % 26) as u8;
        out.push((b'A' + r) as char);
        n = (n - 1) / 26;
    }
    out.iter().rev().collect()
}

pub const TEMPLATE_HELP: &str = "{aisle}, {bay}, {level}, {pos} (A, B…), {position} (1, 2…), {side} (A or B on back-to-back racks), {row}, {col} and {name}; add :2 to pad a number, as in {bay:02}";

/// Fills a naming template such as `{aisle}-{bay:02}-{level}{pos}`. A number placeholder takes a
/// width (`{bay:02}` or `{bay:2}` both give `07`).
pub fn render(template: &str, parts: &NameParts) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after.find('}').ok_or_else(|| format!("An unclosed {{ in the template {template}"))?;
        let token = &after[..close];
        let (key, width) = match token.split_once(':') {
            Some((key, width)) => {
                let width: usize = width.parse().map_err(|_| format!("Bad width in {{{token}}}"))?;
                (key, width)
            }
            None => (token, 0),
        };
        let number = |n: i64| format!("{n:0width$}");
        let value = match key {
            "name" => parts.name.clone(),
            "aisle" => parts.aisle.clone(),
            "side" => parts.side.clone(),
            "pos" => letters(parts.position),
            "position" => number(parts.position),
            "bay" => number(parts.bay),
            "level" => number(parts.level),
            "row" => number(parts.row),
            "col" => number(parts.col),
            _ => return Err(format!("Unknown placeholder {{{key}}}: use {TEMPLATE_HELP}")),
        };
        out.push_str(&value);
        rest = &after[close + 1..];
    }
    if rest.contains('}') {
        return Err(format!("A stray }} in the template {template}"));
    }
    out.push_str(rest);
    Ok(out)
}

/// The region and temperature a zone gives the objects whose centre is inside it.
#[derive(Debug, Clone)]
pub struct ZoneInfo {
    pub rect: Rect,
    pub region: Option<String>,
    pub temperature: Option<f64>,
}

pub fn zones(objects: &[LayoutObject]) -> Vec<ZoneInfo> {
    objects
        .iter()
        .filter(|o| Kind::parse(&o.kind) == Some(Kind::Zone))
        .map(|o| ZoneInfo {
            rect: footprint(o),
            region: o.region.clone().filter(|r| !r.trim().is_empty()),
            temperature: Props::of(o).ok().and_then(|p| p.temperature),
        })
        .collect()
}

fn zone_for<'a>(object: &LayoutObject, zones: &'a [ZoneInfo]) -> Option<&'a ZoneInfo> {
    let (cx, cy) = footprint(object).centre();
    zones.iter().find(|z| z.rect.contains_point(cx, cy))
}

fn inches(mm: f64) -> f32 {
    (mm / super::model::MM_PER_INCH) as f32
}

fn map_rect(r: Rect) -> Rect {
    Rect { x: mm_to_inches(r.x), y: mm_to_inches(r.y), w: mm_to_inches(r.w).max(1), h: mm_to_inches(r.h).max(1) }
}

/// The locations one object makes; none for objects that make none.
pub fn slots_for(object: &LayoutObject, zones: &[ZoneInfo]) -> Result<Vec<Slot>, String> {
    let Some(kind) = Kind::parse(&object.kind) else { return Ok(vec![]) };
    if !kind.generates() {
        return Ok(vec![]);
    }
    let props = Props::of(object)?;
    let zone = zone_for(object, zones);
    let region = object.region.clone().filter(|r| !r.trim().is_empty()).or_else(|| zone.and_then(|z| z.region.clone()));
    let temperature = props.temperature.or_else(|| zone.and_then(|z| z.temperature));
    let what = display_name(object);
    let naming = props.naming_template.trim().to_string();
    let scan = if props.scan_template.trim().is_empty() { naming.clone() } else { props.scan_template.trim().to_string() };
    let base = NameParts { name: object.name.trim().to_string(), aisle: props.aisle.trim().to_string(), ..NameParts::default() };
    let (w, d) = (object.width as f64, object.depth as f64);
    let template_slot = |parts: &NameParts| -> Result<(String, String), String> {
        let name = render(&naming, parts).map_err(|e| format!("{what}: {e}"))?;
        let scan_code = render(&scan, parts).map_err(|e| format!("{what}: {e}"))?;
        Ok((name, scan_code))
    };

    match kind {
        Kind::RackRun | Kind::ShelfUnit => {
            let (bays, levels, positions) = (props.bays.max(1), props.levels.max(1), props.positions.max(1));
            let sides = if props.back_to_back { 2 } else { 1 };
            let count = (bays * levels * positions * sides) as usize;
            if count > MAX_SLOTS_PER_OBJECT {
                return Err(format!("{what} would make {count} locations; the most one object may make is {MAX_SLOTS_PER_OBJECT}"));
            }
            let heights = level_heights(&props, levels, object.height);
            let bay_w = w / bays as f64;
            let pos_w = bay_w / positions as f64;
            let side_d = d / sides as f64;
            let shelf = kind == Kind::ShelfUnit;
            let mut out = Vec::with_capacity(count);
            for side in 1..=sides {
                // Side 1 faces the front (v = depth); side 2 of a back-to-back run faces the back.
                let (v0, front_v) = if side == 1 { (d - side_d, d) } else { (0.0, 0.0) };
                for i in 1..=bays {
                    let bay = if props.count_from.eq_ignore_ascii_case("END") { bays - i + 1 } else { i };
                    let mut z: f64 = 0.0;
                    for level in 1..=levels {
                        let level_h = heights[(level - 1) as usize] as f64;
                        for p in 1..=positions {
                            let u0 = (i - 1) as f64 * bay_w + (p - 1) as f64 * pos_w;
                            let parts = NameParts {
                                bay,
                                level,
                                position: p,
                                side: if sides == 2 { letters(side) } else { String::new() },
                                ..base.clone()
                            };
                            let (name, scan_code) = template_slot(&parts)?;
                            let (cx, cy) = to_floor(object, u0 + pos_w / 2.0, v0 + side_d / 2.0);
                            let (ax, ay) = to_floor(object, u0 + pos_w / 2.0, front_v);
                            out.push(Slot {
                                object_key: object.object_key.clone(),
                                bay,
                                level,
                                position: (side - 1) * positions + p,
                                name,
                                scan_code,
                                region: region.clone(),
                                space_type: if shelf { "SHELF" } else { "RACK" },
                                capacity: props.capacity.max(1),
                                capacity_type: if shelf { "CASE" } else { "PALLET" },
                                shelf_width: inches(pos_w),
                                shelf_depth: inches(side_d),
                                shelf_height: inches(level_h.max(1.0)),
                                temperature,
                                pos_x: cx.round() as i64,
                                pos_y: cy.round() as i64,
                                pos_z: z.round() as i64,
                                access_x: ax.round() as i64,
                                access_y: ay.round() as i64,
                                map: map_rect(rect_to_floor(object, u0, v0, pos_w, side_d)),
                            });
                        }
                        z += level_h;
                    }
                }
            }
            Ok(out)
        }
        Kind::FloorBlock => {
            let (rows, cols) = (props.rows.max(1), props.columns.max(1));
            let count = (rows * cols) as usize;
            if count > MAX_SLOTS_PER_OBJECT {
                return Err(format!("{what} would make {count} locations; the most one object may make is {MAX_SLOTS_PER_OBJECT}"));
            }
            let (cell_w, cell_d) = (w / cols as f64, d / rows as f64);
            let mut out = Vec::with_capacity(count);
            for row in 1..=rows {
                for col in 1..=cols {
                    let parts = NameParts { bay: col, level: 1, position: row, row, col, ..base.clone() };
                    let (name, scan_code) = template_slot(&parts)?;
                    let (u0, v0) = ((col - 1) as f64 * cell_w, (row - 1) as f64 * cell_d);
                    let (cx, cy) = to_floor(object, u0 + cell_w / 2.0, v0 + cell_d / 2.0);
                    let (ax, ay) = to_floor(object, u0 + cell_w / 2.0, d);
                    out.push(Slot {
                        object_key: object.object_key.clone(),
                        bay: col,
                        level: 1,
                        position: row,
                        name,
                        scan_code,
                        region: region.clone(),
                        space_type: "FLOOR",
                        capacity: props.stack.max(1),
                        capacity_type: "PALLET",
                        shelf_width: inches(cell_w),
                        shelf_depth: inches(cell_d),
                        shelf_height: inches((object.height as f64).max(1.0)),
                        temperature,
                        pos_x: cx.round() as i64,
                        pos_y: cy.round() as i64,
                        pos_z: 0,
                        access_x: ax.round() as i64,
                        access_y: ay.round() as i64,
                        map: map_rect(rect_to_floor(object, u0, v0, cell_w, cell_d)),
                    });
                }
            }
            Ok(out)
        }
        Kind::StagingLane | Kind::QuarantineArea => {
            let parts = NameParts { bay: 0, level: 0, position: 0, ..base.clone() };
            let name = if naming.is_empty() { object.name.trim().to_string() } else { render(&naming, &parts).map_err(|e| format!("{what}: {e}"))? };
            let scan_code = if scan.is_empty() { name.clone() } else { render(&scan, &parts).map_err(|e| format!("{what}: {e}"))? };
            let space_type = match kind {
                Kind::QuarantineArea => "QUARANTINE",
                _ if props.cross_dock.unwrap_or(true) => "CROSS_DOCK",
                _ => "FLOOR",
            };
            let rect = footprint(object);
            let (cx, cy) = rect.centre();
            let (ax, ay) = to_floor(object, w / 2.0, d);
            Ok(vec![Slot {
                object_key: object.object_key.clone(),
                bay: 0,
                level: 0,
                position: 0,
                name,
                scan_code,
                region,
                space_type,
                capacity: props.capacity.max(1),
                capacity_type: "PALLET",
                shelf_width: inches(w),
                shelf_depth: inches(d),
                shelf_height: inches((object.height as f64).max(1.0)),
                temperature,
                pos_x: cx.round() as i64,
                pos_y: cy.round() as i64,
                pos_z: 0,
                access_x: ax.round() as i64,
                access_y: ay.round() as i64,
                map: map_rect(rect),
            }])
        }
        _ => Ok(vec![]),
    }
}

/// Each level's height: the ones given, then the rest of the object's height shared evenly.
fn level_heights(props: &Props, levels: i64, height: i64) -> Vec<i64> {
    let levels = levels as usize;
    let given: Vec<i64> = props.level_heights.iter().copied().filter(|h| *h > 0).take(levels).collect();
    let used: i64 = given.iter().sum();
    let left = levels - given.len();
    let each = if left > 0 { ((height - used).max(0) / left as i64).max(1) } else { 0 };
    given.into_iter().chain(std::iter::repeat_n(each, left)).collect()
}

/// Every location a layout makes, and the objects that couldn't make theirs (with why).
pub fn all_slots(objects: &[LayoutObject]) -> (Vec<Slot>, HashMap<String, String>) {
    let zones = zones(objects);
    let mut slots = Vec::new();
    let mut failed = HashMap::new();
    for object in objects {
        match slots_for(object, &zones) {
            Ok(mut made) => slots.append(&mut made),
            Err(e) => {
                failed.insert(object.object_key.clone(), e);
            }
        }
    }
    (slots, failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rack(rotation: i64, props: serde_json::Value) -> LayoutObject {
        LayoutObject {
            object_key: "r1".to_string(),
            kind: "RACK_RUN".to_string(),
            name: "Run C".to_string(),
            x: 1000,
            y: 2000,
            rotation,
            width: 27_000,
            depth: 1100,
            height: 7500,
            region: Some("Bulk".to_string()),
            props,
        }
    }

    #[test]
    fn templates_fill_and_pad() {
        let parts = NameParts { aisle: "C".into(), bay: 7, level: 3, position: 1, ..NameParts::default() };
        assert_eq!(render("{aisle}-{bay:02}-{level}{pos}", &parts).unwrap(), "C-07-3A");
        assert_eq!(render("{aisle}{bay:3}", &parts).unwrap(), "C007");
        assert!(render("{aisle}-{shelf}", &parts).unwrap_err().contains("Unknown placeholder {shelf}"));
        assert!(render("{aisle", &parts).is_err());
        assert_eq!(letters(1), "A");
        assert_eq!(letters(26), "Z");
        assert_eq!(letters(27), "AA");
    }

    #[test]
    fn a_rack_run_makes_one_location_per_bay_level_and_position() {
        let r = rack(0, json!({"bays": 10, "levels": 5, "positions": 2, "aisle": "C", "namingTemplate": "{aisle}-{bay:02}-{level}{pos}"}));
        let slots = slots_for(&r, &[]).unwrap();
        assert_eq!(slots.len(), 100);
        let first = &slots[0];
        assert_eq!((first.name.as_str(), first.bay, first.level, first.position), ("C-01-1A", 1, 1, 1));
        assert_eq!(first.scan_code, "C-01-1A");
        assert_eq!((first.space_type, first.capacity_type, first.region.as_deref()), ("RACK", "PALLET", Some("Bulk")));
        // Bay 1, position A is at the run's start; it is reached from the front face.
        assert_eq!((first.pos_x, first.pos_y), (1000 + 675, 2000 + 550));
        assert_eq!((first.access_x, first.access_y), (1000 + 675, 3100));
        // Levels go up 1.5 m each (7.5 m over 5 levels).
        assert_eq!(slots.iter().find(|s| s.level == 3).unwrap().pos_z, 3000);
        let names: std::collections::HashSet<_> = slots.iter().map(|s| &s.name).collect();
        assert_eq!(names.len(), 100);
    }

    #[test]
    fn bays_can_count_from_the_end_and_back_to_back_runs_have_two_sides() {
        let r = rack(0, json!({"bays": 4, "levels": 1, "positions": 1, "countFrom": "END", "backToBack": true, "namingTemplate": "{side}{bay}"}));
        let slots = slots_for(&r, &[]).unwrap();
        assert_eq!(slots.len(), 8);
        let a4 = slots.iter().find(|s| s.name == "A4").unwrap();
        assert_eq!(a4.pos_x, 1000 + 27_000 / 8, "bay 4 is at the start when counting from the end");
        let b1 = slots.iter().find(|s| s.name == "B1").unwrap();
        assert_eq!(b1.position, 2);
        assert_eq!(b1.access_y, 2000, "side B is reached from the back");
    }

    #[test]
    fn rotation_turns_the_slots_with_the_run() {
        let r = rack(90, json!({"bays": 10, "levels": 1, "positions": 1, "namingTemplate": "{bay}"}));
        let f = footprint(&r);
        assert_eq!((f.w, f.h), (1100, 27_000));
        let slots = slots_for(&r, &[]).unwrap();
        // At 90° the run goes down the floor; bay 1 is at the top, and the front faces left.
        assert_eq!((slots[0].pos_x, slots[0].pos_y), (1000 + 550, 2000 + 1350));
        assert_eq!(slots[0].access_x, 1000);
        assert!(slots.iter().all(|s| f.contains_point(s.pos_x as f64, s.pos_y as f64)));
    }

    #[test]
    fn a_zone_gives_its_region_and_lanes_make_one_location() {
        let zone = LayoutObject {
            object_key: "z".into(), kind: "ZONE".into(), name: "Cold".into(), x: 0, y: 0, rotation: 0, width: 50_000, depth: 50_000,
            height: 0, region: Some("Cold".into()), props: json!({"temperature": 2.0}),
        };
        let lane = LayoutObject {
            object_key: "l".into(), kind: "STAGING_LANE".into(), name: "XD-1".into(), x: 100, y: 100, rotation: 0, width: 3000, depth: 1200,
            height: 0, region: None, props: json!({"capacity": 6}),
        };
        let mut quarantine = lane.clone();
        quarantine.kind = "QUARANTINE_AREA".into();
        quarantine.object_key = "q".into();
        quarantine.name = "QA".into();
        let (slots, failed) = all_slots(&[zone, lane, quarantine]);
        assert!(failed.is_empty());
        assert_eq!(slots.len(), 2);
        assert_eq!((slots[0].name.as_str(), slots[0].space_type, slots[0].capacity), ("XD-1", "CROSS_DOCK", 6));
        assert_eq!((slots[0].region.as_deref(), slots[0].temperature), (Some("Cold"), Some(2.0)));
        assert_eq!((slots[0].bay, slots[0].level, slots[0].position), (0, 0, 0));
        assert_eq!(slots[1].space_type, "QUARANTINE");
    }

    #[test]
    fn a_floor_block_makes_rows_by_columns_with_its_stack_as_capacity() {
        let block = LayoutObject {
            object_key: "f".into(), kind: "FLOOR_BLOCK".into(), name: "Block".into(), x: 0, y: 0, rotation: 0, width: 6000, depth: 4000,
            height: 0, region: None, props: json!({"rows": 2, "columns": 5, "stack": 3, "namingTemplate": "FB-{row}{col:02}"}),
        };
        let slots = slots_for(&block, &[]).unwrap();
        assert_eq!(slots.len(), 10);
        assert_eq!((slots[6].name.as_str(), slots[6].capacity, slots[6].space_type), ("FB-202", 3, "FLOOR"));
    }

    #[test]
    fn too_many_locations_are_refused() {
        let r = rack(0, json!({"bays": 200, "levels": 10, "positions": 11, "namingTemplate": "{bay}-{level}{pos}"}));
        assert!(slots_for(&r, &[]).unwrap_err().contains("would make 22000 locations"));
    }
}
