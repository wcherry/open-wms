use crate::common::{AppState, DbError};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use log::info;

async fn load_unload_is_overdue(app_state: &AppState) -> Result<(), DbError> {
    info!("....Running load_unload_is_overdue Rule");

    // A receiving load is late until it arrives; a shipping load until it is completed
    // (agent_docs/design.md §13).
    let results = sqlx::query_as::<_, (i64, i64, String)>(
    "SELECT warehouse_id, id AS ref_id, 'Load ' || id || ' is running late, expected at ' || expected_delivery || COALESCE(' unloading at dock ' || dock_id, '') AS message
    FROM loads
    WHERE active AND load_type = 'RECEIVING' AND status IN ('SCHEDULED', 'IN_TRANSIT') AND actual_delivery IS NULL
      AND datetime(expected_delivery) < datetime('now')
    UNION
    SELECT warehouse_id, id AS ref_id, 'Load ' || id || ' has not completed loading, expected at ' || expected_delivery || COALESCE(' loading at dock ' || dock_id, '') AS message
    FROM loads
    WHERE active AND load_type = 'SHIPPING' AND status NOT IN ('COMPLETED', 'CANCELLED')
      AND datetime(expected_delivery) < datetime('now')")
    .fetch_all(&app_state.pool).await?;

    let exceptions: Vec<ExceptionDto> = results
        .into_iter()
        .map(|it| ExceptionDto::new(it.2, it.0, ExceptionLevel::Error, ExceptionCode::LoadOverdue, it.1))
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
