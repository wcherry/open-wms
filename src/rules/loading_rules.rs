use crate::common::{AppState, DbError};
use crate::exceptions::{add_unique_exception, ExceptionCode, ExceptionDto, ExceptionLevel};
use log::info;

async fn load_unload_is_overdue(app_state: &AppState) -> Result<(), DbError> {
    info!("....Running load_unload_is_overdue Rule");

    // A receiving load is late until it arrives; a shipping load until it is completed
    // (agent_docs/design.md §13). A load with a live dock appointment is watched by the
    // no-show rule instead (§19.1).
    let results = sqlx::query_as::<_, (i64, i64, String)>(
    "SELECT warehouse_id, id AS ref_id, 'Load ' || id || ' is running late, expected at ' || expected_delivery || COALESCE(' unloading at dock ' || dock_id, '') AS message
    FROM loads
    WHERE active AND load_type = 'RECEIVING' AND status IN ('SCHEDULED', 'IN_TRANSIT') AND actual_delivery IS NULL
      AND datetime(expected_delivery) < datetime('now')
      AND NOT EXISTS (SELECT 1 FROM appointment_loads al JOIN dock_appointments a ON a.id = al.appointment_id
                      WHERE al.load_id = loads.id AND a.status IN ('BOOKED', 'ARRIVED', 'AT_DOCK'))
    UNION
    SELECT warehouse_id, id AS ref_id, 'Load ' || id || ' has not completed loading, expected at ' || expected_delivery || COALESCE(' loading at dock ' || dock_id, '') AS message
    FROM loads
    WHERE active AND load_type = 'SHIPPING' AND status NOT IN ('COMPLETED', 'CANCELLED')
      AND datetime(expected_delivery) < datetime('now')
      AND NOT EXISTS (SELECT 1 FROM appointment_loads al JOIN dock_appointments a ON a.id = al.appointment_id
                      WHERE al.load_id = loads.id AND a.status IN ('BOOKED', 'ARRIVED', 'AT_DOCK'))")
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
    appointment_no_show(app_state).await?;
    trailer_detention(app_state).await?;
    Ok(())
}

/// A trailer in the yard past its carrier's free time with loads not finished (design.md §19.3).
async fn trailer_detention(app_state: &AppState) -> Result<(), DbError> {
    let mut conn = app_state.pool.acquire().await?;
    let detained = crate::yard::service::detained(&mut conn).await?;
    drop(conn);
    let mut added = 0;
    for (warehouse_id, id, message) in detained {
        let ex = ExceptionDto::new(message, warehouse_id, ExceptionLevel::Warning, ExceptionCode::TrailerDetention, id);
        if add_unique_exception(ex, app_state).await? {
            added += 1;
        }
    }
    info!("......Added {added} trailer detention exceptions");
    Ok(())
}

/// A booked truck that hasn't come `appointment_no_show_min` after its appointment (design.md §19.1).
async fn appointment_no_show(app_state: &AppState) -> Result<(), DbError> {
    let mut conn = app_state.pool.acquire().await?;
    let late = crate::appointments::service::no_shows(&mut conn, app_state).await?;
    drop(conn);
    let mut added = 0;
    for (warehouse_id, id, message) in late {
        let ex = ExceptionDto::new(message, warehouse_id, ExceptionLevel::Warning, ExceptionCode::AppointmentNoShow, id);
        if add_unique_exception(ex, app_state).await? {
            added += 1;
        }
    }
    info!("......Added {added} appointment no-show exceptions");
    Ok(())
}
