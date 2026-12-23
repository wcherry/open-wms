use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    pub id: Option<i64>,
    pub name: String,
    /// The putaway region this space belongs to
    pub storage_region: Option<String>,
    pub space_type: String,
    pub scan_code: String,
    pub warehouse_id: i64,
    pub shelf_width: Option<f32>,
    pub shelf_height: Option<f32>,
    pub shelf_depth: Option<f32>,
    pub temperture: Option<f32>,
    /// How many pallets the space holds (default 1)
    #[serde(default = "default_capacity")]
    pub capacity: i64,
    /// Where the space is drawn on the warehouse map, in inches from the top-left corner
    pub map_x: Option<i64>,
    pub map_y: Option<i64>,
    pub map_width: Option<i64>,
    pub map_height: Option<i64>,
    /// Height of the shelf floor above the ground, in the shelf sizes' units (slotting's golden zone, design.md §20.3)
    #[serde(default)]
    pub level_height: Option<f64>,
    /// The most weight the location takes; none means not checked
    #[serde(default)]
    pub max_weight: Option<f64>,
    /// False keeps slotting from using the location (default true)
    #[serde(default)]
    pub slottable: Option<bool>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
    pub active: Option<bool>,
}

fn default_capacity() -> i64 {
    1
}

/// Checks a storage space's capacity and map position before saving.
pub fn validate_storage(storage: &Storage) -> Result<(), String> {
    if storage.name.trim().is_empty() || storage.scan_code.trim().is_empty() {
        return Err("A storage space needs a name and a scan code".to_string());
    }
    let sizes = [storage.shelf_width, storage.shelf_height, storage.shelf_depth];
    if sizes.iter().any(|size| !size.is_some_and(|s| s > 0.0)) {
        return Err("Shelf width, height and depth are required, and must be above 0".to_string());
    }
    if storage.capacity < 1 {
        return Err("Capacity must be at least 1 pallet".to_string());
    }
    if storage.level_height.is_some_and(|h| h < 0.0) || storage.max_weight.is_some_and(|w| w <= 0.0) {
        return Err("Level height can't be negative, and max weight must be above 0".to_string());
    }
    validate_map_position(storage.map_x, storage.map_y, storage.map_width, storage.map_height)
}

/// A map position is all four values or none; positions can't be negative and sizes must be
/// positive.
pub fn validate_map_position(x: Option<i64>, y: Option<i64>, width: Option<i64>, height: Option<i64>) -> Result<(), String> {
    match (x, y, width, height) {
        (None, None, None, None) => Ok(()),
        (Some(x), Some(y), Some(w), Some(h)) if x >= 0 && y >= 0 && w > 0 && h > 0 => Ok(()),
        (Some(_), Some(_), Some(_), Some(_)) => Err("Map positions can't be negative, and map sizes must be above 0".to_string()),
        _ => Err("Give all of mapX, mapY, mapWidth and mapHeight, or none".to_string()),
    }
}
