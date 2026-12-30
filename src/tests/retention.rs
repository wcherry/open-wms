//! Retention and archiving (design.md §24.3; KI-48, KI-56, KI-62, KI-84).

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::Value;

use super::harness::*;
use crate::common::AppState;

async fn exec(state: &AppState, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap_or_else(|e| panic!("{sql}: {e}"));
}

async fn count(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap_or_else(|e| panic!("{sql}: {e}"))
}

/// A lot with an old ledger: received in 2023 and, unless `on_hand`, shipped in 2023 too.
async fn old_lot(state: &AppState, on_hand: bool) -> i64 {
    let status = if on_hand { "STORED" } else { "SHIPPED" };
    let id = sqlx::query("INSERT INTO lots (warehouse_id, sku, item_qty, status, scan_code) VALUES (1, '1000-1000-01', 12, ?, ?)")
        .bind(status)
        .bind(format!("RET-{}", uuid::Uuid::new_v4().simple()))
        .execute(&state.pool)
        .await
        .unwrap()
        .last_insert_rowid();
    exec(state, &format!(
        "INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, created_at) VALUES (1, 'RECEIVE', '1000-1000-01', {id}, 12, 12, '2023-02-01 08:00:00')"
    ))
    .await;
    if !on_hand {
        exec(state, &format!(
            "INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, created_at) VALUES (1, 'SHIP', '1000-1000-01', {id}, 12, -12, '2023-03-01 08:00:00')"
        ))
        .await;
    }
    id
}

#[actix_web::test]
async fn old_history_and_ledger_rows_move_to_the_archive() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let shipped = old_lot(&state, false).await;
    let stored = old_lot(&state, true).await;
    // The shipped lot's history is old; so is an older order version.
    exec(&state, &format!("UPDATE lots_history SET version_at = '2023-03-01 08:00:00' WHERE id = {shipped}")).await;
    let history_rows = count(&state, &format!("SELECT COUNT(*) FROM lots_history WHERE id = {shipped}")).await;
    assert!(history_rows > 0);
    let before = count(&state, "SELECT COUNT(*) FROM inventory_transactions").await;

    let runs = crate::retention::run(&state).await;
    assert!(runs.iter().all(|r| r.error.is_none()), "{runs:?}");
    let ledger_run = runs.iter().find(|r| r.table == "inventory_transactions").unwrap();
    assert_eq!((ledger_run.rows, ledger_run.years.clone()), (2, vec![2023]));
    assert!(crate::retention::archive_path(&state, 2023).exists());

    // Live tables: the shipped lot's rows are gone; the lot on hand keeps its whole ledger.
    assert_eq!(count(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE lot_id = {shipped}")).await, 0);
    assert_eq!(count(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE lot_id = {stored}")).await, 1);
    assert_eq!(count(&state, "SELECT COUNT(*) FROM inventory_transactions").await, before - 2);
    assert_eq!(count(&state, &format!("SELECT COUNT(*) FROM lots_history WHERE id = {shipped}")).await, 0);
    // The balance check still holds.
    let mut conn = state.pool.acquire().await.unwrap();
    assert!(crate::inventory::ledger::mismatches(&mut conn).await.unwrap().is_empty());
    drop(conn);
    // The ledger is still append-only for everyone else.
    assert!(sqlx::query("DELETE FROM inventory_transactions WHERE id = (SELECT MIN(id) FROM inventory_transactions)").execute(&state.pool).await.is_err());

    // Reading the archive back: admins only, through includeArchive.
    let req = test::TestRequest::get().uri(&format!("/api/history/lots/{shipped}")).insert_header(bearer(&admin)).to_request();
    let live = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(live.as_array().unwrap().len(), 0);
    let req = test::TestRequest::get().uri(&format!("/api/history/lots/{shipped}?includeArchive=true")).insert_header(bearer(&admin)).to_request();
    let all = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    assert_eq!(all.as_array().unwrap().len() as i64, history_rows);
    assert_eq!(all[0]["operation"], "INSERT");
    let user = login_user(&app).await;
    let req = test::TestRequest::get().uri(&format!("/api/history/lots/{shipped}?includeArchive=true")).insert_header(bearer(&user)).to_request();
    expect_status(test::call_service(&app, req).await, StatusCode::FORBIDDEN).await;

    let req = test::TestRequest::get().uri(&format!("/api/inventory/transactions?lotId={shipped}&includeArchive=true")).insert_header(bearer(&admin)).to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.headers().get("x-total_count").unwrap(), "2");
    let rows: Value = test::read_body_json(resp).await;
    assert_eq!(rows[0]["txnType"], "SHIP", "newest first across live and archive");
    assert_eq!(rows[1]["txnType"], "RECEIVE");

    // A second run finds nothing more and writes nothing twice.
    let again = crate::retention::run(&state).await;
    assert_eq!(again.iter().find(|r| r.table == "inventory_transactions").unwrap().rows, 0);
    let recorded = count(&state, "SELECT COUNT(*) FROM retention_runs WHERE table_name = 'inventory_transactions'").await;
    assert_eq!(recorded, 1, "a run that moved nothing isn't recorded");
}

#[actix_web::test]
async fn a_lot_whose_ledger_does_not_add_up_stays_live() {
    let state = test_state().await;
    let lot = old_lot(&state, false).await;
    let other = old_lot(&state, false).await;
    // Shipped, but an extra row leaves its ledger at 1 instead of 0.
    exec(&state, &format!(
        "INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, created_at) VALUES (1, 'COUNT', '1000-1000-01', {lot}, 1, 1, '2023-03-02 08:00:00')"
    ))
    .await;
    crate::retention::run(&state).await;
    assert_eq!(count(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE lot_id = {lot}")).await, 3, "an unbalanced lot keeps its rows");
    assert_eq!(count(&state, &format!("SELECT COUNT(*) FROM inventory_transactions WHERE lot_id = {other}")).await, 0);
}

#[actix_web::test]
async fn old_logs_are_deleted() {
    let state = test_state().await;
    let hook = sqlx::query("INSERT INTO integration_webhooks (name, url, events, secret) VALUES ('ERP', 'https://erp.example/hook', '*', 's')")
        .execute(&state.pool)
        .await
        .unwrap()
        .last_insert_rowid();
    exec(&state, &format!("INSERT INTO integration_deliveries (webhook_id, event, status, created_at) VALUES ({hook}, 'test', 'SENT', '2020-01-01 00:00:00'), ({hook}, 'test', 'SENT', CURRENT_TIMESTAMP)")).await;
    exec(&state, &format!(
        "INSERT INTO integration_outbox (webhook_id, event, body, status, updated_at) VALUES
            ({hook}, 'a', '{{}}', 'SENT', '2020-01-01 00:00:00'), ({hook}, 'b', '{{}}', 'DEAD', '2020-01-01 00:00:00'),
            ({hook}, 'c', '{{}}', 'PENDING', '2020-01-01 00:00:00'), ({hook}, 'd', '{{}}', 'SENT', CURRENT_TIMESTAMP)"
    ))
    .await;
    crate::retention::run(&state).await;
    assert_eq!(count(&state, "SELECT COUNT(*) FROM integration_deliveries").await, 1);
    let left: Vec<String> = sqlx::query_scalar("SELECT event FROM integration_outbox ORDER BY event").fetch_all(&state.pool).await.unwrap();
    assert_eq!(left, ["c", "d"], "pending rows wait however old they are");
}

#[actix_web::test]
async fn a_pallet_change_writes_one_history_row() {
    let state = test_state().await;
    let pallet: i64 = sqlx::query_scalar("SELECT MIN(id) FROM pallets").fetch_one(&state.pool).await.unwrap();
    let before = count(&state, &format!("SELECT COUNT(*) FROM pallets_history WHERE id = {pallet}")).await;
    exec(&state, &format!("UPDATE pallets SET updated_by = 1 WHERE id = {pallet}")).await;
    assert_eq!(count(&state, &format!("SELECT COUNT(*) FROM pallets_history WHERE id = {pallet}")).await, before + 1);
}
