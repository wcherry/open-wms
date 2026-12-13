use serde::{Deserialize, Serialize};
use utoipa::ToSchema;


#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ItemDto {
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
    #[serde(default)]
    pub unit_cost: Option<f32>,
    /// Units to add or update (`PATCH /items`); units not sent are kept. A new item without
    /// units gets a base unit from `defaultUom`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uoms: Option<Vec<super::uom::ItemUomDto>>,
}

impl From<&super::domain::Item> for ItemDto {
    fn from(item: &super::domain::Item) -> Self {
        ItemDto {
            id: item.id,
            prefered_warehouse_id: item.prefered_warehouse_id,
            sku: item.sku.clone(),
            name: item.name.clone(),
            default_uom: item.default_uom.clone(),
            safety_stock_qty: item.safety_stock_qty,
            saftey_stock_reorder_qty: item.saftey_stock_reorder_qty,
            prefered_vendor_id: item.prefered_vendor_id,
            default_uom_weight: item.default_uom_weight,
            default_uom_height: item.default_uom_height,
            default_uom_width: item.default_uom_width,
            default_uom_depth: item.default_uom_depth,
            temperture_max: item.temperture_max,
            temperture_min: item.temperture_min,
            image_id: item.image_id.clone(),
            unit_cost: item.unit_cost,
            uoms: None,
        }
    }
}
