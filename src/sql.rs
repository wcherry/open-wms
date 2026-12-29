//! SQL that differs between database engines (agent_docs/design.md §15.10).
//!
//! OpenWMS runs on SQLite. Date arithmetic, string aggregation and "insert unless it exists" are
//! spelled differently on Postgres, so new code builds those fragments here instead of writing
//! SQLite syntax inline. A Postgres port then changes this module (and the `?` placeholders, the
//! `last_insert_rowid()` calls and the migrations; see the plan in design.md §15.10) rather than
//! every query.
//!
//! The functions return SQL text for trusted, constant inputs (column names and numbers chosen by
//! the code); never pass request data.
//!
//! Some helpers have no caller yet: they are ready for the queries the Postgres port moves here.
#![allow(dead_code)]

/// The current time.
pub const NOW: &str = "CURRENT_TIMESTAMP";

/// Today's date.
pub const TODAY: &str = "date('now')";

/// A time `amount` `unit`s ago (`unit`: minutes, hours or days). Postgres: `now() - interval`.
pub fn ago(amount: i64, unit: &str) -> String {
    debug_assert!(matches!(unit, "minutes" | "hours" | "days"));
    format!("datetime('now', '-{amount} {unit}')")
}

/// Whole minutes from `from` to `to` (SQL expressions). Postgres: `EXTRACT(EPOCH FROM to - from) / 60`.
pub fn minutes_between(from: &str, to: &str) -> String {
    format!("CAST((julianday({to}) - julianday({from})) * 1440 AS INTEGER)")
}

/// Whole hours from `from` to `to`.
pub fn hours_between(from: &str, to: &str) -> String {
    format!("CAST((julianday({to}) - julianday({from})) * 24 AS INTEGER)")
}

/// The values of `expr` in a group joined with commas. Postgres: `string_agg(expr::text, ',')`.
pub fn list_agg(expr: &str) -> String {
    format!("group_concat({expr})")
}

/// `INSERT` that skips a row breaking a unique constraint. Postgres: `INSERT ... ON CONFLICT DO NOTHING`.
pub fn insert_ignore(table_and_columns: &str) -> String {
    format!("INSERT OR IGNORE INTO {table_and_columns}")
}

/// The day after a date or timestamp expression. Postgres: `(expr)::date + 1`.
pub fn plus_one_day(expr: &str) -> String {
    format!("datetime({expr}, '+1 day')")
}

/// The year of a timestamp, as an integer. Postgres: `EXTRACT(YEAR FROM expr)::int`.
pub fn year_of(expr: &str) -> String {
    format!("CAST(strftime('%Y', {expr}) AS INTEGER)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn fragments_run_on_sqlite() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let sql = format!(
            "SELECT {}, {}, {} >= {}, {}",
            minutes_between("'2026-01-01 10:00:00'", "'2026-01-01 11:30:00'"),
            hours_between("'2026-01-01 00:00:00'", "'2026-01-02 00:00:00'"),
            NOW,
            ago(7, "days"),
            TODAY
        );
        let (minutes, hours, later, _): (i64, i64, bool, String) = sqlx::query_as(sqlx::AssertSqlSafe(sql)).fetch_one(&pool).await.unwrap();
        assert_eq!((minutes, hours, later), (90, 24, true));
        let list: String = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT {} FROM (SELECT 1 AS v UNION ALL SELECT 2)", list_agg("v"))))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(list, "1,2");
    }
}
