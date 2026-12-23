use serde::{Deserialize, Serialize};
use sqlx::prelude::FromRow;
use utoipa::ToSchema;

#[derive(Debug, Clone, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: Option<i64>,
    pub prefered_warehouse_id: Option<i64>,
    pub sku: String,
    pub name: String,
    pub default_uom: Option<String>,
    pub safety_stock_qty: Option<i32>,
    pub saftey_stock_reorder_qty: Option<i32>,
    pub prefered_vendor_id: Option<i64>,
    pub default_uom_weight: Option<f32>,
    pub default_uom_height: Option<f32>,
    pub default_uom_width: Option<f32>,
    pub default_uom_depth: Option<f32>,
    pub temperture_max: Option<f32>,
    pub temperture_min: Option<f32>,
    pub image_id: Option<String>,
    /// What one unit is worth, for the valuation report
    #[sqlx(default)]
    #[serde(default)]
    pub unit_cost: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, ToSchema, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummary {
    pub id: i64,
    pub prefered_warehouse_id: Option<i64>,
    pub sku: String,
    pub name: String,
    pub default_uom: Option<String>,
    pub safety_stock_qty: Option<i32>,
    pub saftey_stock_reorder_qty: Option<i32>,
    pub prefered_vendor_id: Option<i64>,
    pub default_uom_weight: Option<f32>,
    pub default_uom_height: Option<f32>,
    pub default_uom_width: Option<f32>,
    pub default_uom_depth: Option<f32>,
    pub temperture_max: Option<f32>,
    pub temperture_min: Option<f32>,
    pub image_id: Option<String>,
    /// What one unit is worth, for the valuation report
    #[sqlx(default)]
    #[serde(default)]
    pub unit_cost: Option<f32>,
    pub item_qty: i32,
    pub num_of_lots: i32,
    /// The soonest best-by date of the item's lots; none when no lot has one (non-perishables).
    pub best_by_date: Option<chrono::DateTime<chrono::Utc>>,
    /// The quantity in the item's units, e.g. "3 CS + 4 EA"
    #[sqlx(skip)]
    #[serde(default)]
    pub qty_display: Option<String>,
    /// Units on hold (design.md §16.4)
    #[sqlx(default)]
    #[serde(default)]
    pub held_qty: i64,
    /// The item's ABC class in the warehouse (design.md §20.1); null for all warehouses or before a run
    #[sqlx(default)]
    #[serde(default)]
    pub abc_class: Option<String>,
}
