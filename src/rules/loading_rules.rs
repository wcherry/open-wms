use crate::common::{AppState, DbError};
use crate::exceptions::{add_unique_exception, ExceptionDto};
use log::info;

async fn load_unload_is_overdue(app_state: &AppState) -> Result<(), DbError> {
    info!("....Running inventory_best_buy_date_near_or_past Rule");

    let results = sqlx::query_as::<_, (u64, u64, String)>(    
    "SELECT warehouse_id, id AS ref_id, concat('Load ',id,' is running late, expected at ',expected_delivery,' unloading at dock ',dock_id) AS message 
    FROM loads 
    WHERE load_type='RECEIVING' AND status='TRANSIT' AND actual_delivery IS NULL AND expected_delivery < now()
    UNION 
    SELECT warehouse_id, id AS ref_id, concat('Load ',id,' has not completed loading, expected at ',expected_delivery,' loading at dock ',dock_id) AS message 
    FROM loads 
    WHERE load_type='SHIPPING' AND status='DOCK' AND actual_delivery IS NULL AND expected_delivery < now()")
    .fetch_all(&app_state.pool).await?;

    let exceptions: Vec<ExceptionDto> = results
        .into_iter()
        .map(|it| ExceptionDto::new(it.2, it.0, 0, 2, it.1))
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

pub async fn loading_rules(app_state: &AppState) -> Result<(), DbError> {
    info!("..Running Load Rules");
    load_unload_is_overdue(app_state).await?;
    Ok(())
}
