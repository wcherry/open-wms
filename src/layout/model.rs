//! Layout versions and objects, and the settings each kind of object keeps in `props`.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const DRAFT: &str = "DRAFT";
pub const PUBLISHED: &str = "PUBLISHED";

/// Millimetres in an inch: the old floor map and storage shelf sizes are in inches.
pub const MM_PER_INCH: f64 = 25.4;

pub fn mm_to_inches(mm: i64) -> i64 {
    (mm as f64 / MM_PER_INCH).round() as i64
}

pub fn inches_to_mm(inches: i64) -> i64 {
    (inches as f64 * MM_PER_INCH).round() as i64
}

/// What can be placed on a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An area whose region and temperature the locations inside take
    Zone,
    /// Pallet racking: bays × levels × positions, one location each
    RackRun,
    /// Shelving with small bins: like a rack run, counted in cases
    ShelfUnit,
    /// Pallet spots on the floor in rows × columns
    FloorBlock,
    /// The walking and driving path
    Aisle,
    /// A door on a wall, linked to an existing dock
    DockDoor,
    /// One location: a cross-dock lane, or a floor staging area
    StagingLane,
    /// One QUARANTINE location, where held stock goes
    QuarantineArea,
    Wall,
    Column,
    /// An existing hand-made location placed on the plan (made from the old floor map)
    Space,
}

impl Kind {
    pub const ALL: [Kind; 11] = [
        Kind::Zone, Kind::RackRun, Kind::ShelfUnit, Kind::FloorBlock, Kind::Aisle, Kind::DockDoor,
        Kind::StagingLane, Kind::QuarantineArea, Kind::Wall, Kind::Column, Kind::Space,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Kind::Zone => "ZONE",
            Kind::RackRun => "RACK_RUN",
            Kind::ShelfUnit => "SHELF_UNIT",
            Kind::FloorBlock => "FLOOR_BLOCK",
            Kind::Aisle => "AISLE",
            Kind::DockDoor => "DOCK_DOOR",
            Kind::StagingLane => "STAGING_LANE",
            Kind::QuarantineArea => "QUARANTINE_AREA",
            Kind::Wall => "WALL",
            Kind::Column => "COLUMN",
            Kind::Space => "SPACE",
        }
    }

    pub fn parse(code: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.code() == code)
    }

    /// Objects that take up floor: they may not overlap each other, or an aisle.
    pub fn is_solid(self) -> bool {
        !matches!(self, Kind::Zone | Kind::Aisle | Kind::DockDoor)
    }

    /// Objects that make storage locations when published.
    pub fn generates(self) -> bool {
        matches!(self, Kind::RackRun | Kind::ShelfUnit | Kind::FloorBlock | Kind::StagingLane | Kind::QuarantineArea)
    }

    /// Objects whose locations need a naming template (one location per slot).
    pub fn needs_naming_template(self) -> bool {
        matches!(self, Kind::RackRun | Kind::ShelfUnit | Kind::FloorBlock)
    }
}

/// A version of a warehouse's layout, without its objects.
#[derive(Debug, Clone, Serialize, ToSchema, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LayoutVersion {
    pub id: i64,
    pub warehouse_id: i64,
    pub version: i64,
    /// DRAFT, PUBLISHED or ARCHIVED
    pub status: String,
    /// How sizes are shown: FT or M. They are always stored in millimetres.
    pub units: String,
    /// Millimetres
    pub floor_width: i64,
    /// Millimetres
    pub floor_depth: i64,
    /// Millimetres; 0 when not set
    pub clear_height: i64,
    pub note: Option<String>,
    pub based_on: Option<i64>,
    /// Bumped by every draft save; send it back with the next save
    pub revision: i64,
    pub published_by: Option<i64>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: i64,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// An object on a plan. (x, y) is the top-left of its footprint on the floor, in millimetres;
/// `width` and `depth` are its own size before rotation, so at 90° or 270° the footprint is
/// `depth` wide and `width` deep.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LayoutObject {
    /// Stays the same when the version is copied, so generated locations keep their rows
    pub object_key: String,
    /// ZONE, RACK_RUN, SHELF_UNIT, FLOOR_BLOCK, AISLE, DOCK_DOOR, STAGING_LANE, QUARANTINE_AREA, WALL, COLUMN or SPACE
    pub kind: String,
    #[serde(default)]
    pub name: String,
    pub x: i64,
    pub y: i64,
    /// 0, 90, 180 or 270, clockwise
    #[serde(default)]
    pub rotation: i64,
    pub width: i64,
    pub depth: i64,
    #[serde(default)]
    pub height: i64,
    /// The storage region of its locations; a generating object without one takes its zone's
    pub region: Option<String>,
    /// The kind's settings (see `Props`)
    #[serde(default = "empty_props")]
    #[schema(value_type = Object)]
    pub props: serde_json::Value,
}

fn empty_props() -> serde_json::Value {
    serde_json::json!({})
}

/// A version with its objects.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LayoutDetail {
    pub version: LayoutVersion,
    pub objects: Vec<LayoutObject>,
}

/// A draft's contents, saved in one call.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DraftDto {
    /// The revision the editor loaded; a save from an older one is refused (409)
    pub revision: i64,
    pub units: String,
    pub floor_width: i64,
    pub floor_depth: i64,
    #[serde(default)]
    pub clear_height: i64,
    pub note: Option<String>,
    pub objects: Vec<LayoutObject>,
}

/// Opens a draft: a copy of the published version, or of the version named.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewDraftDto {
    pub from_version_id: Option<i64>,
}

/// A layout written out to reuse in another building. Links to docks and hand-made locations
/// are dropped on import, and the objects get new keys.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LayoutExport {
    /// Always `open-wms-layout`
    pub format: String,
    /// 1
    pub format_version: i64,
    pub units: String,
    pub floor_width: i64,
    pub floor_depth: i64,
    #[serde(default)]
    pub clear_height: i64,
    pub objects: Vec<LayoutObject>,
}

pub const EXPORT_FORMAT: &str = "open-wms-layout";

/// An object an admin saved to place again.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LayoutTemplate {
    pub id: i64,
    pub warehouse_id: i64,
    pub name: String,
    pub kind: String,
    pub width: i64,
    pub depth: i64,
    pub height: i64,
    #[schema(value_type = Object)]
    pub props: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LayoutTemplateDto {
    pub name: String,
    pub kind: String,
    pub width: i64,
    pub depth: i64,
    #[serde(default)]
    pub height: i64,
    #[serde(default = "empty_props")]
    #[schema(value_type = Object)]
    pub props: serde_json::Value,
}

/// The settings of an object, by kind. Every field is optional in the JSON; unused ones are
/// ignored.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Props {
    // Rack runs and shelf units
    pub bays: i64,
    pub levels: i64,
    /// Positions (pallet places or bins) per bay and level
    pub positions: i64,
    /// Two faces back to back, each reached from its own aisle
    pub back_to_back: bool,
    /// Height of each level in mm, from the floor up; the object's height split evenly if not set
    pub level_heights: Vec<i64>,
    /// Bays count from START (the object's left end at 0°) or END
    pub count_from: String,
    /// The aisle code used in templates: `{aisle}`
    pub aisle: String,
    // Floor blocks
    pub rows: i64,
    pub columns: i64,
    /// Pallets stacked per floor spot (its capacity)
    pub stack: i64,
    // Every generating kind
    pub naming_template: String,
    /// Defaults to the naming template
    pub scan_template: String,
    /// Pallets (or cases, for shelf bins) per location; per lane or quarantine area for those
    pub capacity: i64,
    pub temperature: Option<f64>,
    // Staging lanes: CROSS_DOCK (the default) or a plain FLOOR location
    pub cross_dock: Option<bool>,
    // Aisles
    pub one_way: bool,
    // Links
    pub dock_id: Option<i64>,
    pub storage_id: Option<i64>,
    // Zones: PICK, RESERVE, STAGING or QUARANTINE (Group B's D1: roles are derived; this is a label)
    pub role: String,
}

impl Props {
    pub fn of(object: &LayoutObject) -> Result<Props, String> {
        serde_json::from_value(object.props.clone()).map_err(|e| format!("{}: bad settings ({e})", display_name(object)))
    }
}

/// How an object is named in messages: its name, or its kind.
pub fn display_name(object: &LayoutObject) -> String {
    if object.name.trim().is_empty() {
        Kind::parse(&object.kind).map(|k| k.code().to_lowercase().replace('_', " ")).unwrap_or_else(|| object.kind.clone())
    } else {
        object.name.clone()
    }
}

/// A problem the check found. Errors block publishing; warnings don't.
#[derive(Debug, Clone, Serialize, ToSchema, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// ERROR or WARNING
    pub severity: String,
    /// e.g. OVERLAP, OFF_FLOOR, NARROW_AISLE, DOCK_BLOCKED, NO_NAMING_TEMPLATE, DUPLICATE_NAME
    pub code: String,
    pub message: String,
    /// The objects concerned
    pub object_keys: Vec<String>,
}

impl Problem {
    pub fn error(code: &str, message: impl Into<String>, keys: &[&str]) -> Problem {
        Problem { severity: "ERROR".to_string(), code: code.to_string(), message: message.into(), object_keys: keys.iter().map(|k| k.to_string()).collect() }
    }

    pub fn warning(code: &str, message: impl Into<String>, keys: &[&str]) -> Problem {
        Problem { severity: "WARNING".to_string(), ..Problem::error(code, message, keys) }
    }

    pub fn is_error(&self) -> bool {
        self.severity == "ERROR"
    }
}

/// A location the layout would add (or bring back), with its slot.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiffAdded {
    /// Set when a retired location of the same slot comes back
    pub id: Option<i64>,
    pub name: String,
    pub scan_code: String,
    pub object_key: String,
    pub bay: i64,
    pub level: i64,
    pub position: i64,
}

/// A location the layout would change.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiffChanged {
    pub id: i64,
    pub name: String,
    /// The fields that change, e.g. name, scanCode, region, position
    pub fields: Vec<String>,
}

/// A location the layout would retire, and why it can't be if it is in use.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DiffRemoved {
    pub id: i64,
    pub name: String,
    /// Empty when the location can be retired; otherwise e.g. "2 lots", "1 open task"
    pub in_use: Vec<String>,
}

/// What publishing would do to the warehouse's locations.
#[derive(Debug, Clone, Default, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocationDiff {
    pub added: Vec<DiffAdded>,
    pub changed: Vec<DiffChanged>,
    pub removed: Vec<DiffRemoved>,
    /// Locations that keep their row and change nothing
    pub unchanged: i64,
}

/// The check's answer: problems, and the location diff.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LayoutCheck {
    pub problems: Vec<Problem>,
    pub diff: LocationDiff,
    /// No errors, and no location to be removed is in use
    pub can_publish: bool,
}

/// What publishing did.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PublishResult {
    pub version: LayoutVersion,
    pub added: i64,
    pub changed: i64,
    pub removed: i64,
    /// Locations given a walk order (`pick_sequence`) from the aisles; 0 without aisles
    pub walk_order: i64,
}
