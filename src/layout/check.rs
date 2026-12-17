//! The draft check: everything wrong with a plan that can be found without the database's stock.
//! The location diff, and whether removed locations are in use, are in `service`.

use std::collections::{HashMap, HashSet};

use super::generate::{all_slots, footprint, Rect, Slot, MAX_SLOTS_PER_LAYOUT};
use super::model::{display_name, Kind, LayoutObject, Problem, Props};

/// How far in front of a dock door must be clear, in mm.
pub const DOCK_APPROACH_MM: i64 = 3000;
/// Most objects in one version.
pub const MAX_OBJECTS: usize = 5000;

/// What the check needs to know about the rest of the warehouse.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub floor_width: i64,
    pub floor_depth: i64,
    pub min_aisle_width: i64,
    /// The warehouse's active docks, by id
    pub docks: HashMap<i64, String>,
    /// Active hand-made locations, by id (those a SPACE object may link to)
    pub spaces: HashMap<i64, String>,
    /// Names and scan codes of active locations the layout doesn't make or link, which a
    /// generated location may not reuse
    pub other_names: HashSet<String>,
    pub other_scan_codes: HashSet<String>,
}

/// The problems with a plan, and the locations it makes.
pub fn check(objects: &[LayoutObject], ctx: &Context) -> (Vec<Problem>, Vec<Slot>) {
    let mut problems = Vec::new();
    if objects.len() > MAX_OBJECTS {
        problems.push(Problem::error("TOO_MANY_OBJECTS", format!("A layout may have at most {MAX_OBJECTS} objects"), &[]));
    }
    let floor = Rect { x: 0, y: 0, w: ctx.floor_width, h: ctx.floor_depth };

    let mut seen_keys = HashSet::new();
    let mut shapes: Vec<(&LayoutObject, Kind, Rect)> = Vec::new();
    for object in objects {
        let key = object.object_key.as_str();
        let what = display_name(object);
        if !seen_keys.insert(key) {
            problems.push(Problem::error("DUPLICATE_KEY", format!("Two objects have the key {key}"), &[key]));
            continue;
        }
        let Some(kind) = Kind::parse(&object.kind) else {
            problems.push(Problem::error("UNKNOWN_KIND", format!("{what}: unknown kind {}", object.kind), &[key]));
            continue;
        };
        if object.width <= 0 || object.depth <= 0 || object.height < 0 {
            problems.push(Problem::error("BAD_SIZE", format!("{what} needs a width and depth above 0"), &[key]));
            continue;
        }
        if ![0, 90, 180, 270].contains(&object.rotation) {
            problems.push(Problem::error("BAD_ROTATION", format!("{what}: rotation must be 0, 90, 180 or 270"), &[key]));
            continue;
        }
        let rect = footprint(object);
        if rect.x < 0 || rect.y < 0 || rect.right() > floor.w || rect.bottom() > floor.h {
            problems.push(Problem::error("OFF_FLOOR", format!("{what} is partly off the floor"), &[key]));
        }
        match Props::of(object) {
            Ok(props) => check_props(object, kind, &props, rect, ctx, &mut problems),
            Err(e) => problems.push(Problem::error("BAD_SETTINGS", e, &[key])),
        }
        shapes.push((object, kind, rect));
    }

    // Solid objects may not overlap each other, and nothing solid may stand in an aisle.
    for (i, (a, ka, ra)) in shapes.iter().enumerate() {
        for (b, kb, rb) in &shapes[i + 1..] {
            let clash = (ka.is_solid() && kb.is_solid())
                || (ka.is_solid() && *kb == Kind::Aisle)
                || (*ka == Kind::Aisle && kb.is_solid());
            if clash && ra.overlaps(rb) {
                problems.push(Problem::error(
                    "OVERLAP",
                    format!("{} overlaps {}", display_name(a), display_name(b)),
                    &[&a.object_key, &b.object_key],
                ));
            }
        }
    }

    // Pick paths walk the aisles: racks need some, and every aisle must reach every other.
    let stores = shapes.iter().any(|(_, k, _)| matches!(k, Kind::RackRun | Kind::ShelfUnit | Kind::FloorBlock));
    let aisles: Vec<LayoutObject> = shapes.iter().filter(|(_, k, _)| *k == Kind::Aisle).map(|(o, _, _)| (*o).clone()).collect();
    if aisles.is_empty() {
        if stores {
            problems.push(Problem::warning("NO_AISLES", "There are no aisles, so pick paths and the walk order can't be worked out", &[]));
        }
    } else if !super::paths::Graph::build(super::paths::aisle_lines(&aisles), &[]).connected() {
        let keys: Vec<&str> = aisles.iter().map(|o| o.object_key.as_str()).collect();
        problems.push(Problem::warning(
            "AISLES_NOT_CONNECTED",
            "Not every aisle can be reached from every other: aisles must meet, and one-way aisles must lead somewhere",
            &keys,
        ));
    }

    // Dock doors sit on a wall, with room in front of them.
    for (door, kind, rect) in &shapes {
        if *kind != Kind::DockDoor {
            continue;
        }
        let Some(approach) = approach(rect, &floor) else {
            problems.push(Problem::warning("DOCK_NOT_ON_WALL", format!("{} isn't on an outside wall", display_name(door)), &[&door.object_key]));
            continue;
        };
        for (other, ko, ro) in &shapes {
            if ko.is_solid() && approach.overlaps(ro) {
                problems.push(Problem::error(
                    "DOCK_BLOCKED",
                    format!("{} blocks dock door {}", display_name(other), display_name(door)),
                    &[&door.object_key, &other.object_key],
                ));
            }
        }
    }

    // Links: a dock or hand-made location may be placed once.
    let mut docks_used: HashMap<i64, &str> = HashMap::new();
    let mut spaces_used: HashMap<i64, &str> = HashMap::new();
    for (object, kind, _) in &shapes {
        let Ok(props) = Props::of(object) else { continue };
        let key = object.object_key.as_str();
        let link = match kind {
            Kind::DockDoor => props.dock_id.map(|id| (id, &mut docks_used, "dock")),
            Kind::Space => props.storage_id.map(|id| (id, &mut spaces_used, "location")),
            _ => None,
        };
        if let Some((id, used, what)) = link {
            if let Some(first) = used.insert(id, key) {
                problems.push(Problem::error("DUPLICATE_LINK", format!("The same {what} is placed twice"), &[first, key]));
            }
        }
    }

    // The locations: they must generate, and names and scan codes must be unique.
    let (slots, failed) = all_slots(objects);
    for (key, why) in &failed {
        problems.push(Problem::error("CANT_GENERATE", why.clone(), &[key]));
    }
    if slots.len() > MAX_SLOTS_PER_LAYOUT {
        problems.push(Problem::error("TOO_MANY_LOCATIONS", format!("The layout would make {} locations; the most is {MAX_SLOTS_PER_LAYOUT}", slots.len()), &[]));
    }
    duplicates(&slots, |s| &s.name, &ctx.other_names, "DUPLICATE_NAME", "name", &mut problems);
    duplicates(&slots, |s| &s.scan_code, &ctx.other_scan_codes, "DUPLICATE_SCAN_CODE", "scan code", &mut problems);
    for slot in &slots {
        if slot.name.trim().is_empty() || slot.scan_code.trim().is_empty() {
            problems.push(Problem::error("BLANK_NAME", "A location would have no name or scan code: give the object a name or a template", &[&slot.object_key]));
            break;
        }
    }
    (problems, slots)
}

fn check_props(object: &LayoutObject, kind: Kind, props: &Props, rect: Rect, ctx: &Context, problems: &mut Vec<Problem>) {
    let key = object.object_key.as_str();
    let what = display_name(object);
    if kind.needs_naming_template() && props.naming_template.trim().is_empty() {
        problems.push(Problem::error("NO_NAMING_TEMPLATE", format!("{what} needs a naming template for its locations"), &[key]));
    }
    match kind {
        Kind::RackRun | Kind::ShelfUnit => {
            if props.bays < 1 || props.levels < 1 || props.positions < 1 {
                problems.push(Problem::error("BAD_SETTINGS", format!("{what} needs at least 1 bay, level and position"), &[key]));
            }
            // Each side numbers its positions from 1, so only {side} tells them apart.
            if props.back_to_back && !props.naming_template.trim().is_empty() && !props.naming_template.contains("{side") {
                problems.push(Problem::error("NO_SIDE_IN_TEMPLATE", format!("{what} is back to back: put {{side}} in its naming template to tell side A from side B"), &[key]));
            }
            if props.levels > 0 && object.height <= 0 && props.level_heights.is_empty() {
                problems.push(Problem::warning("NO_HEIGHT", format!("{what} has no height, so its levels have none"), &[key]));
            }
        }
        Kind::FloorBlock if props.rows < 1 || props.columns < 1 => {
            problems.push(Problem::error("BAD_SETTINGS", format!("{what} needs at least 1 row and column"), &[key]));
        }
        Kind::StagingLane | Kind::QuarantineArea if object.name.trim().is_empty() && props.naming_template.trim().is_empty() => {
            problems.push(Problem::error("NO_NAMING_TEMPLATE", format!("A {} needs a name: it becomes its location's name", kind.code().to_lowercase().replace('_', " ")), &[key]));
        }
        Kind::Aisle => {
            let width = rect.w.min(rect.h);
            if width < ctx.min_aisle_width {
                problems.push(Problem::error("NARROW_AISLE", format!("{what} is {width} mm wide; aisles must be at least {} mm", ctx.min_aisle_width), &[key]));
            }
        }
        Kind::DockDoor => match props.dock_id {
            None => problems.push(Problem::error("UNLINKED_DOCK", format!("{what}: choose the dock this door is"), &[key])),
            Some(id) if !ctx.docks.contains_key(&id) => {
                problems.push(Problem::error("UNLINKED_DOCK", format!("{what}: dock {id} isn't an active dock of this warehouse"), &[key]))
            }
            _ => {}
        },
        Kind::Space => match props.storage_id {
            None => problems.push(Problem::error("UNLINKED_SPACE", format!("{what}: choose the location it is"), &[key])),
            Some(id) if !ctx.spaces.contains_key(&id) => {
                problems.push(Problem::error("UNLINKED_SPACE", format!("{what}: location {id} isn't an active hand-made location of this warehouse"), &[key]))
            }
            _ => {}
        },
        _ => {}
    }
}

/// The strip inside the floor in front of a door on an outside wall.
fn approach(door: &Rect, floor: &Rect) -> Option<Rect> {
    if door.y <= 0 {
        Some(Rect { x: door.x, y: door.bottom(), w: door.w, h: DOCK_APPROACH_MM })
    } else if door.bottom() >= floor.h {
        Some(Rect { x: door.x, y: door.y - DOCK_APPROACH_MM, w: door.w, h: DOCK_APPROACH_MM })
    } else if door.x <= 0 {
        Some(Rect { x: door.right(), y: door.y, w: DOCK_APPROACH_MM, h: door.h })
    } else if door.right() >= floor.w {
        Some(Rect { x: door.x - DOCK_APPROACH_MM, y: door.y, w: DOCK_APPROACH_MM, h: door.h })
    } else {
        None
    }
}

fn duplicates(
    slots: &[Slot],
    value: impl Fn(&Slot) -> &String,
    others: &HashSet<String>,
    code: &str,
    what: &str,
    problems: &mut Vec<Problem>,
) {
    let mut seen: HashMap<String, &str> = HashMap::new();
    let mut reported = HashSet::new();
    for slot in slots {
        let v = value(slot).trim().to_lowercase();
        if v.is_empty() {
            continue;
        }
        if others.contains(&v) && reported.insert(v.clone()) {
            problems.push(Problem::error(code, format!("Another location already has the {what} {}", value(slot)), &[&slot.object_key]));
        } else if let Some(first) = seen.get(&v) {
            if reported.insert(v.clone()) {
                problems.push(Problem::error(code, format!("Two locations would have the {what} {}", value(slot)), &[first, &slot.object_key]));
            }
        } else {
            seen.insert(v, &slot.object_key);
        }
        if reported.len() >= 20 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn obj(key: &str, kind: &str, x: i64, y: i64, w: i64, d: i64, props: serde_json::Value) -> LayoutObject {
        LayoutObject { object_key: key.into(), kind: kind.into(), name: key.into(), x, y, rotation: 0, width: w, depth: d, height: 6000, region: None, props }
    }

    fn ctx() -> Context {
        Context { floor_width: 50_000, floor_depth: 30_000, min_aisle_width: 1800, docks: HashMap::from([(1, "#1".to_string())]), ..Context::default() }
    }

    fn codes(problems: &[Problem]) -> Vec<&str> {
        problems.iter().map(|p| p.code.as_str()).collect()
    }

    #[test]
    fn a_clean_plan_has_no_problems() {
        let objects = vec![
            obj("a", "RACK_RUN", 1000, 1000, 20_000, 1100, json!({"bays": 8, "levels": 4, "positions": 2, "namingTemplate": "A-{bay:02}-{level}{pos}"})),
            obj("aisle", "AISLE", 1000, 2100, 20_000, 3000, json!({})),
            obj("b", "RACK_RUN", 1000, 5100, 20_000, 1100, json!({"bays": 8, "levels": 4, "positions": 2, "namingTemplate": "B-{bay:02}-{level}{pos}"})),
            obj("door", "DOCK_DOOR", 30_000, 29_000, 3000, 1000, json!({"dockId": 1})),
            obj("zone", "ZONE", 0, 0, 25_000, 10_000, json!({})),
        ];
        let (problems, slots) = check(&objects, &ctx());
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(slots.len(), 128);
    }

    #[test]
    fn overlaps_off_floor_objects_and_racks_in_aisles_are_found() {
        let objects = vec![
            obj("a", "WALL", 0, 0, 5000, 200, json!({})),
            obj("b", "COLUMN", 4000, 100, 500, 500, json!({})),
            obj("c", "COLUMN", 49_800, 100, 500, 500, json!({})),
            obj("aisle", "AISLE", 10_000, 0, 2000, 10_000, json!({})),
            obj("d", "COLUMN", 10_500, 500, 400, 400, json!({})),
            obj("zone", "ZONE", 0, 0, 20_000, 20_000, json!({})),
        ];
        let (problems, _) = check(&objects, &ctx());
        assert_eq!(codes(&problems), ["OFF_FLOOR", "OVERLAP", "OVERLAP"], "{problems:?}");
        assert_eq!(problems[1].object_keys, ["a", "b"]);
        assert_eq!(problems[2].object_keys, ["aisle", "d"]);
    }

    #[test]
    fn pick_paths_need_joined_aisles() {
        let rack = obj("r", "RACK_RUN", 1000, 1000, 10_000, 1100, json!({"bays": 2, "levels": 1, "positions": 1, "namingTemplate": "R{bay}"}));
        let (problems, _) = check(&[rack.clone()], &ctx());
        assert_eq!(codes(&problems), ["NO_AISLES"]);
        assert!(!problems[0].is_error());
        // Two aisles that don't meet
        let apart = vec![rack.clone(), obj("a1", "AISLE", 1000, 2100, 10_000, 3000, json!({})), obj("a2", "AISLE", 1000, 20_000, 10_000, 3000, json!({}))];
        let (problems, _) = check(&apart, &ctx());
        assert_eq!(codes(&problems), ["AISLES_NOT_CONNECTED"]);
        assert_eq!(problems[0].object_keys, ["a1", "a2"]);
        // Joined by a cross aisle, but one way into a dead end
        let mut joined = apart.clone();
        joined.push(obj("x", "AISLE", 11_000, 2100, 3000, 20_900, json!({})));
        assert!(check(&joined, &ctx()).0.is_empty());
        joined[1].props = json!({"oneWay": true});
        assert_eq!(codes(&check(&joined, &ctx()).0), ["AISLES_NOT_CONNECTED"]);
    }

    #[test]
    fn narrow_aisles_and_blocked_or_unlinked_docks_are_found() {
        let objects = vec![
            obj("aisle", "AISLE", 1000, 1000, 10_000, 1200, json!({})),
            obj("door", "DOCK_DOOR", 30_000, 29_000, 3000, 1000, json!({"dockId": 1})),
            obj("pallets", "FLOOR_BLOCK", 30_500, 27_000, 2000, 1500, json!({"rows": 1, "columns": 1, "namingTemplate": "P{col}"})),
            obj("door2", "DOCK_DOOR", 40_000, 29_000, 3000, 1000, json!({})),
            obj("door3", "DOCK_DOOR", 20_000, 15_000, 3000, 1000, json!({"dockId": 9})),
        ];
        let (problems, _) = check(&objects, &ctx());
        let found = codes(&problems);
        for code in ["NARROW_AISLE", "DOCK_BLOCKED", "UNLINKED_DOCK", "DOCK_NOT_ON_WALL"] {
            assert!(found.contains(&code), "{code} missing from {found:?}");
        }
        assert_eq!(found.iter().filter(|c| **c == "UNLINKED_DOCK").count(), 2);
        assert!(!problems.iter().find(|p| p.code == "DOCK_NOT_ON_WALL").unwrap().is_error());
    }

    #[test]
    fn generating_objects_need_a_template_and_unique_names() {
        let mut c = ctx();
        c.other_names.insert("x-1".to_string());
        let objects = vec![
            obj("a", "RACK_RUN", 1000, 1000, 5000, 1000, json!({"bays": 2, "levels": 1, "positions": 1})),
            obj("b", "SHELF_UNIT", 1000, 5000, 5000, 1000, json!({"bays": 2, "levels": 1, "positions": 1, "namingTemplate": "S-{bay}"})),
            obj("c", "SHELF_UNIT", 1000, 9000, 5000, 1000, json!({"bays": 2, "levels": 1, "positions": 1, "namingTemplate": "S-{bay}"})),
            obj("d", "FLOOR_BLOCK", 10_000, 1000, 2000, 2000, json!({"rows": 1, "columns": 1, "namingTemplate": "X-{col}"})),
            obj("e", "FLOOR_BLOCK", 15_000, 1000, 2000, 2000, json!({"rows": 1, "columns": 1, "namingTemplate": "{bin}"})),
        ];
        let (problems, _) = check(&objects, &c);
        let found = codes(&problems);
        assert!(found.contains(&"NO_NAMING_TEMPLATE"), "{found:?}");
        assert!(found.contains(&"CANT_GENERATE"), "{found:?}");
        let dup = problems.iter().filter(|p| p.code == "DUPLICATE_NAME").map(|p| p.message.as_str()).collect::<Vec<_>>();
        assert!(dup.contains(&"Two locations would have the name S-1"), "{dup:?}");
        assert!(dup.contains(&"Another location already has the name X-1"), "{dup:?}");
    }

    #[test]
    fn a_back_to_back_run_needs_the_side_in_its_names() {
        let without = obj("b", "RACK_RUN", 1000, 1000, 5400, 2200, json!({"bays": 2, "levels": 1, "positions": 1, "backToBack": true, "namingTemplate": "B-{bay}"}));
        let (problems, _) = check(&[without], &ctx());
        assert!(problems.iter().any(|p| p.code == "NO_SIDE_IN_TEMPLATE"), "{problems:?}");
        let with = obj("b", "RACK_RUN", 1000, 1000, 5400, 2200, json!({"bays": 2, "levels": 1, "positions": 1, "backToBack": true, "namingTemplate": "B{side}-{bay}"}));
        let (problems, slots) = check(&[with], &ctx());
        assert!(problems.iter().all(|p| p.code != "NO_SIDE_IN_TEMPLATE" && p.code != "DUPLICATE_NAME"), "{problems:?}");
        let names: Vec<&str> = slots.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["BA-1", "BA-2", "BB-1", "BB-2"]);
    }
}
