//! The guard against new SQLite-only SQL (design.md §24.7, roadmap J7 step 1): date arithmetic,
//! string aggregation, "insert unless it exists" and `last_insert_rowid` are spelled differently
//! on Postgres, so new code builds them with `src/sql.rs` (or `RETURNING id`). Files that had some
//! when the guard landed may keep that many, never more; lower a file's number when you move its
//! SQL into `sql.rs`, and remove it when it reaches 0.

use std::collections::BTreeMap;
use std::path::Path;

/// What counts as SQLite-only, matched case-insensitively.
const PATTERNS: [&str; 8] = ["julianday(", "datetime('now", "last_insert_rowid", "group_concat(", "insert or ignore", "insert or replace", "strftime(", "date('now"];

/// Files allowed some, and how many.
const BASELINE: &[(&str, usize)] = &[
    ("src/appointments/accounts.rs", 2),
    ("src/appointments/carrier.rs", 1),
    ("src/appointments/service.rs", 4),
    ("src/auth/events.rs", 3),
    ("src/auth/users.rs", 1),
    ("src/cycle_counts/service.rs", 4),
    ("src/dashboard/mod.rs", 9),
    ("src/exceptions/actions.rs", 1),
    ("src/exceptions/service.rs", 2),
    ("src/integrations/mod.rs", 3),
    ("src/inventory/ledger.rs", 1),
    ("src/inventory/service.rs", 2),
    ("src/kitting/service.rs", 3),
    ("src/kpis/service.rs", 4),
    ("src/labels/mod.rs", 1),
    ("src/labor/service.rs", 9),
    ("src/layout/overlay.rs", 7),
    ("src/loads/service.rs", 3),
    ("src/maintenance/service.rs", 1),
    ("src/mobile/service.rs", 1),
    ("src/picking/service.rs", 3),
    ("src/quality/service.rs", 1),
    ("src/receipts/service.rs", 3),
    ("src/receiving/cross_dock.rs", 2),
    ("src/replenishment/service.rs", 1),
    ("src/reports/schedules.rs", 5),
    ("src/returns/rma.rs", 4),
    ("src/rules/loading_rules.rs", 2),
    ("src/rules/operations_rules.rs", 12),
    ("src/slotting/service.rs", 3),
    ("src/space/service.rs", 4),
    ("src/storage/service.rs", 1),
    ("src/tasks/floor.rs", 14),
    ("src/transfers/service.rs", 3),
    ("src/velocity/service.rs", 5),
    ("src/warehouses/service.rs", 2),
    ("src/workers/service.rs", 2),
    ("src/yard/service.rs", 13),
];

fn count(text: &str) -> usize {
    let lower = text.to_lowercase();
    PATTERNS.iter().map(|p| lower.matches(p).count()).sum()
}

fn walk(dir: &Path, found: &mut BTreeMap<String, usize>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            if !name.ends_with("src/tests") {
                walk(&path, found);
            }
        } else if name.ends_with(".rs") && !name.ends_with("src/sql.rs") {
            let n = count(&std::fs::read_to_string(&path).unwrap());
            if n > 0 {
                found.insert(name, n);
            }
        }
    }
}

#[test]
fn no_new_sqlite_only_sql() {
    let mut found = BTreeMap::new();
    walk(Path::new("src"), &mut found);
    let allowed: BTreeMap<&str, usize> = BASELINE.iter().copied().collect();
    let over: Vec<String> = found
        .iter()
        .filter(|(file, n)| **n > allowed.get(file.as_str()).copied().unwrap_or(0))
        .map(|(file, n)| format!("{file}: {n} (allowed {})", allowed.get(file.as_str()).copied().unwrap_or(0)))
        .collect();
    assert!(over.is_empty(), "SQLite-only SQL added; build it with src/sql.rs instead:\n{}", over.join("\n"));
}

/// The baseline only goes down: a file with fewer than its number must have it lowered.
#[test]
fn the_baseline_is_current() {
    let mut found = BTreeMap::new();
    walk(Path::new("src"), &mut found);
    let stale: Vec<String> = BASELINE
        .iter()
        .filter(|(file, n)| found.get(*file).copied().unwrap_or(0) < *n)
        .map(|(file, n)| format!("{file}: {} (baseline {n})", found.get(*file).copied().unwrap_or(0)))
        .collect();
    assert!(stale.is_empty(), "Lower these in BASELINE:\n{}", stale.join("\n"));
}

#[test]
fn the_patterns_are_recognised() {
    assert_eq!(count("SELECT julianday(x), DATETIME('now'), group_concat(y) FROM t; INSERT OR IGNORE INTO t"), 4);
    assert_eq!(count("crate::sql::ago(7, \"days\")"), 0);
}
