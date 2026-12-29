//! Retention and archiving (design.md §24.3; KI-48, KI-56, KI-62).
//!
//! Once a day (`archive_run_hour`), per tenant:
//! - **Archived:** history versions older than `history_retention_days`, and the ledger rows of
//!   lots that are no longer on hand whose last row is older than `ledger_retention_days`. A lot
//!   on hand keeps its whole ledger, so the balance check (§16.1) still holds. Rows go to an
//!   archive database per tenant and year (`<ARCHIVE_DIR>/<tenant>/<year>.db`, same columns): each
//!   batch is copied, the copy checked (row count and a checksum), and only then removed from the
//!   live table.
//! - **Deleted:** delivery logs (`delivery_retention_days`), sent or dead outbox rows
//!   (`outbox_retention_days`), report runs (`report_run_retention_days`) and spent refresh tokens.
//!
//! Archived rows are read back by the history and ledger APIs with `includeArchive=true`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::{Duration, Utc};
use log::{info, warn};
use serde::Serialize;
use sqlx::{AssertSqlSafe, SqliteConnection};
use utoipa::ToSchema;

use crate::common::{db_time, AppState};

/// Rows moved per batch.
pub const BATCH: usize = 5000;
/// Batches per table per run, so one run never holds the database for long.
const MAX_BATCHES: usize = 40;
const ALIAS: &str = "arch";

/// A history table: its key and the time of each version.
pub struct Archived {
    pub table: &'static str,
    pub pk: &'static str,
    pub time: &'static str,
}

pub const HISTORY: [Archived; 4] = [
    Archived { table: "lots_history", pk: "version_id", time: "version_at" },
    Archived { table: "pallets_history", pk: "version_id", time: "version_at" },
    Archived { table: "loads_history", pk: "version_id", time: "version_at" },
    Archived { table: "orders_history", pk: "version_id", time: "version_at" },
];

pub const LEDGER: Archived = Archived { table: "inventory_transactions", pk: "id", time: "created_at" };

/// The archive file of a tenant for a year.
pub fn archive_path(app: &AppState, year: i32) -> PathBuf {
    app.config.archive_dir.join(&app.tenant).join(format!("{year}.db"))
}

/// The years a tenant has archive files for, oldest first.
pub fn archive_years(app: &AppState) -> Vec<i32> {
    let dir = app.config.archive_dir.join(&app.tenant);
    let mut years: Vec<i32> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".db")).and_then(|y| y.parse().ok()))
                .collect()
        })
        .unwrap_or_default();
    years.sort();
    years
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn id_list(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

async fn columns(conn: &mut SqliteConnection, schema: &str, table: &str) -> Result<Vec<String>, String> {
    let rows: Vec<(String,)> = sqlx::query_as(AssertSqlSafe(format!("SELECT name FROM pragma_table_info('{table}', '{schema}') ORDER BY cid")))
        .fetch_all(&mut *conn)
        .await
        .map_err(err)?;
    Ok(rows.into_iter().map(|(name,)| name).collect())
}

/// Attaches a year's archive file to the connection (creating it) as `arch`.
pub async fn attach(conn: &mut SqliteConnection, app: &AppState, year: i32) -> Result<(), String> {
    let path = archive_path(app, year);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Creating {}: {e}", dir.display()))?;
    }
    // A URI with mode=rwc: a connection opened in memory (the tests) would otherwise attach an
    // in-memory database too, as ATTACH takes the main database's open flags.
    let uri = format!("file:{}?mode=rwc", path.to_string_lossy().replace('?', "%3f").replace('#', "%23"));
    sqlx::query(AssertSqlSafe(format!("ATTACH DATABASE ? AS {ALIAS}"))).bind(uri).execute(&mut *conn).await.map_err(err)?;
    Ok(())
}

pub async fn detach(conn: &mut SqliteConnection) {
    if let Err(e) = sqlx::query(AssertSqlSafe(format!("DETACH DATABASE {ALIAS}"))).execute(&mut *conn).await {
        warn!("Couldn't detach an archive file: {e}");
    }
}

/// Whether the attached archive has the table.
pub async fn archive_has(conn: &mut SqliteConnection, table: &str) -> Result<bool, String> {
    sqlx::query_scalar(AssertSqlSafe(format!("SELECT EXISTS (SELECT 1 FROM {ALIAS}.sqlite_master WHERE type = 'table' AND name = ?)")))
        .bind(table)
        .fetch_one(&mut *conn)
        .await
        .map_err(err)
}

/// Row count, key total and the total length of every column's quoted value: equal on both sides
/// only when the copy holds the same rows.
async fn checksum(conn: &mut SqliteConnection, schema: &str, t: &Archived, cols: &[String], ids: &str) -> Result<(i64, i64, i64), String> {
    let row = cols.iter().map(|c| format!("quote({c})")).collect::<Vec<_>>().join(" || '|' || ");
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT COUNT(*), COALESCE(SUM({pk}), 0), COALESCE(SUM(LENGTH({row})), 0) FROM {schema}.{table} WHERE {pk} IN ({ids})",
        pk = t.pk,
        table = t.table
    )))
    .fetch_one(&mut *conn)
    .await
    .map_err(err)
}

/// Copies the rows to their years' archive files, checks each copy, then removes them from the
/// live table. Returns the years written.
async fn move_batch(app: &AppState, t: &Archived, ids: &[i64]) -> Result<BTreeSet<i32>, String> {
    let ids = id_list(ids);
    let mut conn = app.pool.acquire().await.map_err(err)?;
    let years: Vec<(i32,)> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT DISTINCT {year} FROM {table} WHERE {pk} IN ({ids})",
        year = crate::sql::year_of(t.time),
        table = t.table,
        pk = t.pk
    )))
    .fetch_all(&mut *conn)
    .await
    .map_err(err)?;
    let cols = columns(&mut conn, "main", t.table).await?;
    let col_list = cols.join(", ");
    let mut written = BTreeSet::new();
    for (year,) in years {
        let year_ids: Vec<(i64,)> = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {pk} FROM {table} WHERE {pk} IN ({ids}) AND {year_sql} = ?",
            pk = t.pk,
            table = t.table,
            year_sql = crate::sql::year_of(t.time)
        )))
        .bind(year)
        .fetch_all(&mut *conn)
        .await
        .map_err(err)?;
        let year_ids = id_list(&year_ids.into_iter().map(|(id,)| id).collect::<Vec<_>>());
        attach(&mut conn, app, year).await?;
        let copied: Result<(), String> = async {
            sqlx::query(AssertSqlSafe(format!("CREATE TABLE IF NOT EXISTS {ALIAS}.{table} AS SELECT {col_list} FROM main.{table} WHERE 0", table = t.table)))
                .execute(&mut *conn)
                .await
                .map_err(err)?;
            sqlx::query(AssertSqlSafe(format!("CREATE UNIQUE INDEX IF NOT EXISTS {ALIAS}.{table}_pk ON {table} ({pk})", table = t.table, pk = t.pk)))
                .execute(&mut *conn)
                .await
                .map_err(err)?;
            // A rerun after a crash finds some rows copied already.
            sqlx::query(AssertSqlSafe(format!(
                "{} SELECT {col_list} FROM main.{table} WHERE {pk} IN ({year_ids})",
                crate::sql::insert_ignore(&format!("{ALIAS}.{} ({col_list})", t.table)),
                table = t.table,
                pk = t.pk
            )))
            .execute(&mut *conn)
            .await
            .map_err(err)?;
            let live = checksum(&mut conn, "main", t, &cols, &year_ids).await?;
            let copy = checksum(&mut conn, ALIAS, t, &cols, &year_ids).await?;
            if live != copy {
                return Err(format!("The archive copy of {} for {year} doesn't match ({live:?} live, {copy:?} copied); nothing was removed", t.table));
            }
            Ok(())
        }
        .await;
        detach(&mut conn).await;
        copied?;
        written.insert(year);
    }
    // Every copy checked: remove the rows. The ledger's delete trigger lets the archiver through
    // while its gate row exists, which is only ever inside this transaction.
    let gate = t.table == LEDGER.table;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await.map_err(err)?;
    let removed: Result<(), sqlx::Error> = async {
        if gate {
            sqlx::query("INSERT INTO archive_gate (opened_by) VALUES ('archiver')").execute(&mut *conn).await?;
        }
        sqlx::query(AssertSqlSafe(format!("DELETE FROM {} WHERE {} IN ({ids})", t.table, t.pk))).execute(&mut *conn).await?;
        if gate {
            sqlx::query("DELETE FROM archive_gate").execute(&mut *conn).await?;
        }
        Ok(())
    }
    .await;
    match removed {
        Ok(()) => sqlx::query("COMMIT").execute(&mut *conn).await.map_err(err)?,
        Err(e) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return Err(e.to_string());
        }
    };
    Ok(written)
}

/// What one table's run did.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TableRun {
    pub table: String,
    /// ARCHIVE or DELETE
    pub action: String,
    pub rows: i64,
    pub years: Vec<i32>,
    pub error: Option<String>,
}

async fn record(app: &AppState, run: &TableRun) {
    if run.rows == 0 && run.error.is_none() {
        return;
    }
    let years = (!run.years.is_empty()).then(|| run.years.iter().map(i32::to_string).collect::<Vec<_>>().join(","));
    if let Err(e) = sqlx::query(
        "INSERT INTO retention_runs (table_name, action, rows_moved, years, error, finished_at) VALUES (?, ?, ?, ?, ?, CURRENT_TIMESTAMP)",
    )
    .bind(&run.table)
    .bind(&run.action)
    .bind(run.rows)
    .bind(years)
    .bind(run.error.as_deref().map(|e| e.chars().take(500).collect::<String>()))
    .execute(&app.pool)
    .await
    {
        warn!("Couldn't record a retention run: {e}");
    }
}

fn cutoff(app: &AppState, setting: &str, default: i64) -> String {
    db_time(Utc::now() - Duration::days(app.get_setting_as_i64_or_default(0, setting, default).max(1)))
}

/// Archives one table in batches until nothing is due or the run's budget is spent.
async fn archive_table<F, Fut>(app: &AppState, t: &Archived, mut next: F) -> TableRun
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<Vec<i64>, String>>,
{
    let mut run = TableRun { table: t.table.to_string(), action: "ARCHIVE".to_string(), rows: 0, years: vec![], error: None };
    let mut years = BTreeSet::new();
    for _ in 0..MAX_BATCHES {
        let ids = match next().await {
            Ok(ids) if ids.is_empty() => break,
            Ok(ids) => ids,
            Err(e) => {
                run.error = Some(e);
                break;
            }
        };
        match move_batch(app, t, &ids).await {
            Ok(written) => {
                run.rows += ids.len() as i64;
                years.extend(written);
            }
            Err(e) => {
                warn!("Archiving {} stopped: {e}", t.table);
                run.error = Some(e);
                break;
            }
        }
    }
    run.years = years.into_iter().collect();
    run
}

/// History versions older than `history_retention_days`.
async fn archive_history(app: &AppState, t: &Archived) -> TableRun {
    let before = cutoff(app, "history_retention_days", 730);
    archive_table(app, t, || {
        let before = before.clone();
        async move {
            let rows: Vec<(i64,)> = sqlx::query_as(AssertSqlSafe(format!(
                "SELECT {pk} FROM {table} WHERE {time} < ? ORDER BY {pk} LIMIT {BATCH}",
                pk = t.pk,
                table = t.table,
                time = t.time
            )))
            .bind(before)
            .fetch_all(&app.pool)
            .await
            .map_err(err)?;
            Ok(rows.into_iter().map(|(id,)| id).collect())
        }
    })
    .await
}

/// The ledger rows of lots no longer on hand whose last row is older than
/// `ledger_retention_days` and whose rows add up to zero: whole lots at a time, so the balance
/// check still holds for every lot, live or archived.
async fn archive_ledger(app: &AppState) -> TableRun {
    let before = cutoff(app, "ledger_retention_days", 730);
    archive_table(app, &LEDGER, || {
        let before = before.clone();
        async move {
            let lots: Vec<(i64,)> = sqlx::query_as(AssertSqlSafe(format!(
                "SELECT l.id FROM lots l
                 WHERE NOT (COALESCE(l.status, '') IN ({on_hand}))
                   AND EXISTS (SELECT 1 FROM inventory_transactions t WHERE t.lot_id = l.id)
                   AND NOT EXISTS (SELECT 1 FROM inventory_transactions t WHERE t.lot_id = l.id AND t.created_at >= ?)
                   -- Balanced: archiving must never hide a lot whose ledger doesn't add up.
                   AND (SELECT SUM(t.qty_delta) FROM inventory_transactions t WHERE t.lot_id = l.id) = 0
                 ORDER BY l.id LIMIT 500",
                on_hand = crate::inventory::ledger::ON_HAND_STATUSES.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(", ")
            )))
            .bind(before)
            .fetch_all(&app.pool)
            .await
            .map_err(err)?;
            if lots.is_empty() {
                return Ok(vec![]);
            }
            let lots = id_list(&lots.into_iter().map(|(id,)| id).collect::<Vec<_>>());
            let rows: Vec<(i64,)> = sqlx::query_as(AssertSqlSafe(format!("SELECT id FROM inventory_transactions WHERE lot_id IN ({lots}) ORDER BY id")))
                .fetch_all(&app.pool)
                .await
                .map_err(err)?;
            Ok(rows.into_iter().map(|(id,)| id).collect())
        }
    })
    .await
}

/// Deletes what nobody needs once it is old: `(table, condition with one cutoff ?, setting, default)`.
async fn delete_old(app: &AppState) -> Vec<TableRun> {
    let rules: [(&str, &str, &str, i64); 6] = [
        ("integration_deliveries", "created_at < ?", "delivery_retention_days", 90),
        ("notification_deliveries", "created_at < ?", "delivery_retention_days", 90),
        ("integration_outbox", "status IN ('SENT', 'DEAD') AND updated_at < ?", "outbox_retention_days", 30),
        ("push_outbox", "status IN ('SENT', 'DEAD') AND updated_at < ?", "outbox_retention_days", 30),
        ("report_runs", "ran_at < ? AND id NOT IN (SELECT run_id FROM report_downloads WHERE downloaded_at IS NULL AND expires_at > CURRENT_TIMESTAMP)", "report_run_retention_days", 90),
        ("refresh_tokens", "(revoked_at IS NOT NULL OR expires_at < CURRENT_TIMESTAMP) AND created_at < ?", "delivery_retention_days", 90),
    ];
    let mut runs = vec![];
    for (table, condition, setting, default) in rules {
        let before = cutoff(app, setting, default);
        let mut run = TableRun { table: table.to_string(), action: "DELETE".to_string(), rows: 0, years: vec![], error: None };
        if table == "report_runs" {
            // Their download links go first (spent or expired, as the condition keeps live ones).
            let done = sqlx::query("DELETE FROM report_downloads WHERE run_id IN (SELECT id FROM report_runs WHERE ran_at < ?)").bind(&before).execute(&app.pool).await;
            if let Err(e) = done {
                run.error = Some(e.to_string());
                runs.push(run);
                continue;
            }
        }
        match sqlx::query(AssertSqlSafe(format!("DELETE FROM {table} WHERE {condition}"))).bind(&before).execute(&app.pool).await {
            Ok(done) => run.rows = done.rows_affected() as i64,
            Err(e) => run.error = Some(e.to_string()),
        }
        runs.push(run);
    }
    runs
}

/// One retention run for the tenant: archive, then delete. Never fails; each table's outcome is
/// recorded in `retention_runs` and returned.
pub async fn run(app: &AppState) -> Vec<TableRun> {
    let mut runs = vec![];
    for t in &HISTORY {
        runs.push(archive_history(app, t).await);
    }
    runs.push(archive_ledger(app).await);
    runs.extend(delete_old(app).await);
    for r in &runs {
        record(app, r).await;
        if r.rows > 0 {
            info!("......Retention: {} {} rows of {} (tenant {})", r.action.to_lowercase(), r.rows, r.table, app.tenant);
        }
    }
    runs
}

/// A query parameter for [`read_archive`].
#[derive(Debug, Clone)]
pub enum Bind {
    Int(i64),
    Text(String),
}

/// Reads rows from every archive file of the tenant: `sql` names the table as `{table}`, which
/// becomes the archive's copy, and may join live tables (users, storage) by name. Years whose
/// file lacks the table are skipped.
pub async fn read_archive<T>(app: &AppState, table: &str, sql: &str, binds: &[Bind]) -> Result<Vec<T>, String>
where
    T: for<'r> sqlx::FromRow<'r, sqlx::sqlite::SqliteRow> + Send + Unpin,
{
    let mut out = vec![];
    for year in archive_years(app) {
        let mut conn = app.pool.acquire().await.map_err(err)?;
        attach(&mut conn, app, year).await?;
        let rows: Result<Vec<T>, String> = async {
            if !archive_has(&mut conn, table).await? {
                return Ok(vec![]);
            }
            let text = sql.replace("{table}", &format!("{ALIAS}.{table}"));
            let mut query = sqlx::query_as::<_, T>(AssertSqlSafe(text));
            for b in binds {
                query = match b {
                    Bind::Int(v) => query.bind(*v),
                    Bind::Text(v) => query.bind(v.clone()),
                };
            }
            query.fetch_all(&mut *conn).await.map_err(err)
        }
        .await;
        detach(&mut conn).await;
        out.extend(rows?);
    }
    Ok(out)
}
