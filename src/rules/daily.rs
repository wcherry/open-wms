//! Daily jobs (agent_docs/design.md §20): work the rules loop does once a day per tenant, after
//! the hour its setting names (UTC), even across restarts. `job_runs` remembers the last day.

use chrono::{Timelike, Utc};
use log::{info, warn};
use sqlx::query;

use crate::common::AppState;

pub mod job {
    pub const VELOCITY: &str = "VELOCITY";
    pub const SPACE: &str = "SPACE";
    pub const ARCHIVE: &str = "ARCHIVE";
}

/// Claims today's run of `job` when it is past `run_hour` (0–23, UTC) and it hasn't run today.
/// Only one caller gets true per day.
pub async fn claim(app: &AppState, job: &str, run_hour: i64) -> Result<bool, sqlx::Error> {
    let now = Utc::now();
    if (now.hour() as i64) < run_hour.clamp(0, 23) {
        return Ok(false);
    }
    let today = now.date_naive().to_string();
    let done = query(
        "INSERT INTO job_runs (job, last_run_on) VALUES (?, ?)
         ON CONFLICT(job) DO UPDATE SET last_run_on = excluded.last_run_on, last_run_at = CURRENT_TIMESTAMP
         WHERE job_runs.last_run_on < excluded.last_run_on",
    )
    .bind(job)
    .bind(&today)
    .execute(&app.pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

async fn note(app: &AppState, job: &str, text: &str) {
    let _ = query("UPDATE job_runs SET note = ? WHERE job = ?").bind(text.chars().take(255).collect::<String>()).bind(job).execute(&app.pool).await;
}

/// Runs the daily jobs that are due.
pub async fn daily_jobs(app: &AppState) -> Result<(), sqlx::Error> {
    if claim(app, job::VELOCITY, app.get_setting_as_i64_or_default(0, "abc_run_hour", 2)).await? {
        match crate::velocity::service::run_all(app).await {
            Ok(runs) => {
                let skus: i64 = runs.iter().map(|r| r.skus).sum();
                info!("......Ranked {skus} SKUs by velocity in {} warehouses", runs.len());
                note(app, job::VELOCITY, &format!("{skus} SKUs")).await;
            }
            Err(e) => {
                warn!("Velocity run failed: {e:?}");
                note(app, job::VELOCITY, &format!("failed: {e:?}")).await;
            }
        }
    }
    if claim(app, job::SPACE, app.get_setting_as_i64_or_default(0, "space_snapshot_hour", 1)).await? {
        match crate::space::service::snapshot_all(app).await {
            Ok((rows, alerts)) => {
                info!("......Took {rows} space snapshot rows, {alerts} regions nearly full");
                note(app, job::SPACE, &format!("{rows} rows, {alerts} alerts")).await;
            }
            Err(e) => {
                warn!("Space snapshot failed: {e:?}");
                note(app, job::SPACE, &format!("failed: {e:?}")).await;
            }
        }
    }
    // Old history and ledger rows to the archive, old logs deleted (design.md §24.3).
    if claim(app, job::ARCHIVE, app.get_setting_as_i64_or_default(0, "archive_run_hour", 3)).await? {
        let runs = crate::retention::run(app).await;
        let moved: i64 = runs.iter().map(|r| r.rows).sum();
        let failed: Vec<&str> = runs.iter().filter(|r| r.error.is_some()).map(|r| r.table.as_str()).collect();
        let text = if failed.is_empty() { format!("{moved} rows") } else { format!("{moved} rows; failed: {}", failed.join(", ")) };
        note(app, job::ARCHIVE, &text).await;
    }
    // Each warehouse's day just ended, against the KPI targets (claimed per warehouse inside).
    if let Err(e) = crate::kpis::service::check_targets(app).await {
        warn!("KPI target check failed: {e:?}");
    }
    Ok(())
}
