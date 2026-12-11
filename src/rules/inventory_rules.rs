use chrono::{Duration, Utc};

use crate::common::{AppState, DbError};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use crate::inventory::find_all_inventory;
use log::info;

async fn inventory_best_buy_date_near_or_past(app_state: &AppState) -> Result<(), DbError> {
    info!("....Running inventory_best_buy_date_near_or_past Rule");
    let current = Utc::now();
    let best_by_date_warning_days = app_state.get_setting_as_i64_or_default(0,"best_by_date_warning_days", 7);
    let near = current + Duration::days(best_by_date_warning_days);
    let inventory = find_all_inventory(app_state).await?;
    let exceptions: Vec<ExceptionDto> = inventory
        .into_iter()
        .filter_map(|it| {
            if it.item_best_by_date.is_some() && it.item_best_by_date.unwrap() <= current {
                Some(ExceptionDto::new(
                    format!(
                        "Item {} ({}) has expired on {}",
                        it.name,
                        it.sku,
                        it.item_best_by_date.unwrap().format("%Y-%m-%d")
                    ),
                    it.warehouse_id.unwrap_or(0),
                    ExceptionLevel::Error,
                    ExceptionCode::LotExpiry,
                    it.lot_id,
                ))
            } else if it.item_best_by_date.is_some() && it.item_best_by_date.unwrap() <= near {
                Some(ExceptionDto::new(
                    format!(
                        "Item {} ({}) is close to expiring on {}",
                        it.name,
                        it.sku,
                        it.item_best_by_date.unwrap().format("%Y-%m-%d")
                    ),
                    it.warehouse_id.unwrap_or(0),
                    ExceptionLevel::Warning,
                    ExceptionCode::LotExpiry,
                    it.lot_id,
                ))
            } else {
                None
            }
        })
        .collect();

    let mut new_exceptions_count = 0;
    for ex in exceptions {
        if add_unique_exception(ex, app_state).await? {
            new_exceptions_count += 1;
        }
    }
    // if new_exceptions_count > 0 {
    info!("......Added {new_exceptions_count} new exceptions");
    // }
    Ok(())
}

pub async fn inventory_rules(app_state: &AppState) -> Result<(), DbError> {
    info!("..Running Inventory Rules");
    inventory_best_buy_date_near_or_past(app_state).await?;
    Ok(())
}
