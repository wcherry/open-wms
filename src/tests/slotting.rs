//! Group E step E2: slotting optimization (agent_docs/design.md §20.3).
//!
//! Warehouse 3 gets three pick faces in pick-sequence order (no mapped dock, so SEQUENCE
//! costs): F1 (1) holds the slow S2, F2 (2) the medium S3, F3 (10) the fast S1; T1 (20) is empty
//! and NS is empty but not slottable.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

async fn call<S, B>(app: &S, req: test::TestRequest, token: &str, expected: StatusCode) -> Value
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    expect_status(test::call_service(app, req.insert_header(bearer(token)).to_request()).await, expected).await
}

async fn exec(state: &AppState, sql: &str) -> i64 {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap().last_insert_rowid()
}

async fn scalar(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

async fn location(state: &AppState, name: &str, seq: i64, slottable: bool) -> i64 {
    exec(
        state,
        &format!(
            "INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, capacity, pick_sequence, level_height, slottable)
             VALUES ('{name}', 'SLOT', 'SHELF', '{name}', 3, 10, 10, 10, 1, {seq}, 30, {slottable})"
        ),
    )
    .await
}

/// A face at `storage` for `sku` with `qty` on its own pallet.
async fn face(state: &AppState, storage: i64, sku: &str, qty: i64) -> i64 {
    exec(state, &format!("INSERT INTO items (sku, name, default_uom) VALUES ('{sku}', 'Item {sku}', 'Each')")).await;
    let pallet = exec(state, &format!("INSERT INTO pallets (scan_code, warehouse_id) VALUES ('P-{sku}', 3)")).await;
    exec(state, &format!("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id, pallet_id) VALUES ('STORED', 3, '{sku}', {qty}, {storage}, {pallet})")).await;
    exec(state, &format!("INSERT INTO pick_faces (warehouse_id, storage_id, sku, min_qty, max_qty) VALUES (3, {storage}, '{sku}', 1, 10)")).await
}

async fn picks(state: &AppState, sku: &str, n: i64) {
    for _ in 0..n {
        let r = scalar(state, "SELECT COALESCE(MAX(ref_id), 200000) + 1 FROM inventory_transactions WHERE ref_type = 'PICK'").await;
        exec(state, &format!("INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, from_status, to_status, ref_type, ref_id)
                              VALUES (3, 'PICK', '{sku}', 0, 1, 0, 'STORED', 'PICKED', 'PICK', {r})")).await;
    }
}

struct Layout {
    f1: i64,
    f3: i64,
    t1: i64,
    face_s1: i64,
    face_s2: i64,
}

async fn layout(state: &AppState) -> Layout {
    exec(state, "UPDATE storage_space SET active = false WHERE warehouse_id = 3").await;
    exec(state, "UPDATE lots SET active = false WHERE warehouse_id = 3").await;
    exec(state, "UPDATE pick_faces SET active = false WHERE warehouse_id = 3").await;
    exec(state, "UPDATE docks SET map_x = NULL, map_y = NULL WHERE warehouse_id = 3").await;
    let f1 = location(state, "F1", 1, true).await;
    let f2 = location(state, "F2", 2, true).await;
    let f3 = location(state, "F3", 10, true).await;
    let t1 = location(state, "T1", 20, true).await;
    location(state, "NS", 3, false).await;
    let face_s2 = face(state, f1, "S2", 5).await;
    face(state, f2, "S3", 5).await;
    let face_s1 = face(state, f3, "S1", 5).await;
    picks(state, "S1", 10).await;
    picks(state, "S3", 5).await;
    picks(state, "S2", 1).await;
    Layout { f1, f3, t1, face_s1, face_s2 }
}

async fn face_at(state: &AppState, face: i64) -> i64 {
    scalar(state, &format!("SELECT storage_id FROM pick_faces WHERE id = {face}")).await
}

async fn open_tasks(state: &AppState, sku: &str) -> Vec<(i64, i64)> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT t.id, t.to_storage_id FROM work_tasks t JOIN lots l ON l.id = t.lot_id WHERE t.ref_type = 'SLOTTING_MOVE' AND t.status = 'OPEN' AND l.sku = '{sku}'"
    )))
    .fetch_all(&state.pool)
    .await
    .unwrap()
}

#[actix_web::test]
async fn a_run_swaps_the_fastest_sku_nearer_through_a_temporary_location_and_faces_follow_the_stock() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let l = layout(&state).await;
    let run = || test::TestRequest::post().uri("/api/slotting/runs").set_json(json!({"warehouseId": 3}));

    call(&app, run(), &user, StatusCode::FORBIDDEN).await;
    let refused = call(&app, run(), &admin, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("ABC"), "{refused}");
    call(&app, test::TestRequest::post().uri("/api/velocity/run").set_json(json!({"warehouseId": 3})), &admin, StatusCode::OK).await;

    // Coverage and costs
    let c = call(&app, test::TestRequest::get().uri("/api/slotting/coverage?warehouseId=3"), &user, StatusCode::OK).await;
    assert_eq!((c["costMode"].as_str(), c["pickFaces"].as_i64(), c["locationsWithCost"].as_i64(), c["hasVelocity"].as_bool()), (Some("SEQUENCE"), Some(3), Some(5), Some(true)));
    let f3 = c["locationCosts"].as_array().unwrap().iter().find(|x| x["name"] == "F3").unwrap();
    assert_eq!((f3["base"].as_f64(), f3["goldenPenalty"].as_f64(), f3["cost"].as_f64()), (Some(10.0), Some(0.0), Some(10.0)));

    // S1 (10 picks, cost 10) and S2 (1 pick, cost 1) trade: (10 − 1) × (10 − 1) = 81. S3 (cost 2) has nothing slower nearer left
    let r = call(&app, run(), &admin, StatusCode::CREATED).await;
    assert_eq!((r["status"].as_str(), r["costMode"].as_str(), r["moves"].as_i64(), r["expectedSaving"].as_f64()), (Some("DRAFT"), Some("SEQUENCE"), Some(2), Some(81.0)), "{r}");
    // Weighted cost (10×10 + 5×2 + 1×1) / 16 = 6.9 → (10×1 + 5×2 + 1×10) / 16 = 1.9
    assert_eq!((r["costBefore"].as_f64(), r["costAfter"].as_f64()), (Some(6.9), Some(1.9)));
    let moves = r["proposed"].as_array().unwrap();
    assert_eq!(moves.len(), 2);
    let lead = &moves[0];
    assert_eq!((lead["sku"].as_str(), lead["fromName"].as_str(), lead["toName"].as_str(), lead["travelSaving"].as_f64()), (Some("S1"), Some("F3"), Some("F1"), Some(81.0)));
    assert!(lead["reason"].as_str().unwrap().contains("S2 takes its place"), "{lead}");
    assert_eq!(moves[1]["swapWithMoveId"], lead["id"]);
    let run_id = r["id"].as_i64().unwrap();

    // Apply the lead: its pair comes with it; S1 goes out to T1 first (NS isn't slottable)
    let applied = call(&app, test::TestRequest::put().uri(&format!("/api/slotting/runs/{run_id}/apply")).set_json(json!({"moveIds": [lead["id"]]})), &admin, StatusCode::OK).await;
    assert_eq!(applied["status"], "APPLIED");
    let lead_now = applied["proposed"].as_array().unwrap().iter().find(|m| m["id"] == lead["id"]).unwrap();
    assert_eq!((lead_now["status"].as_str(), lead_now["phase"].as_str(), lead_now["viaName"].as_str(), lead_now["openTasks"].as_i64()), (Some("TASKED"), Some("TO_TEMP"), Some("T1"), Some(1)));
    assert_eq!(applied["proposed"].as_array().unwrap().iter().find(|m| m["id"] != lead["id"]).unwrap()["status"], "ACCEPTED");
    call(&app, test::TestRequest::put().uri(&format!("/api/slotting/runs/{run_id}/apply")).set_json(json!({"moveIds": [lead["id"]]})), &admin, StatusCode::CONFLICT).await;
    assert_eq!((face_at(&state, l.face_s1).await, face_at(&state, l.face_s2).await), (l.f3, l.f1), "faces don't move before the stock");
    assert!(open_tasks(&state, "S2").await.is_empty(), "S2 waits for F1 to empty");

    let confirm = |id: i64, scan: &str| test::TestRequest::put().uri(&format!("/api/tasks/{id}/confirm")).set_json(json!({"toStorageScanCode": scan}));
    // 1. S1 → T1: its face goes with it, S2 gets its task
    let t = open_tasks(&state, "S1").await;
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].1, l.t1);
    call(&app, confirm(t[0].0, "T1"), &admin, StatusCode::OK).await;
    assert_eq!(face_at(&state, l.face_s1).await, l.t1);
    let t = open_tasks(&state, "S2").await;
    assert_eq!(t.iter().map(|x| x.1).collect::<Vec<_>>(), vec![l.f3]);
    // 2. S2 → F3: S2's face follows, S1 goes on from T1 to F1
    call(&app, confirm(t[0].0, "F3"), &admin, StatusCode::OK).await;
    assert_eq!(face_at(&state, l.face_s2).await, l.f3);
    let t = open_tasks(&state, "S1").await;
    assert_eq!(t.iter().map(|x| x.1).collect::<Vec<_>>(), vec![l.f1]);
    // 3. S1 → F1: done
    call(&app, confirm(t[0].0, "F1"), &admin, StatusCode::OK).await;
    assert_eq!(face_at(&state, l.face_s1).await, l.f1);
    let done = call(&app, test::TestRequest::get().uri(&format!("/api/slotting/runs/{run_id}")), &user, StatusCode::OK).await;
    assert_eq!((done["movesDone"].as_i64(), done["movesTasked"].as_i64()), (Some(2), Some(0)), "{done}");
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM lots WHERE storage_id = {} AND sku = 'S1' AND active AND status = 'STORED'", l.f1)).await, 1);
    // MOVE rows in the ledger, as any move task
    assert_eq!(scalar(&state, "SELECT COUNT(DISTINCT ref_id) FROM inventory_transactions WHERE txn_type = 'MOVE' AND ref_type = 'WORK_TASK' AND sku IN ('S1', 'S2')").await, 3);

    // Now nothing is worth moving
    let again = call(&app, run(), &admin, StatusCode::CREATED).await;
    assert_eq!(again["moves"], 0, "{again}");
    let runs = call(&app, test::TestRequest::get().uri("/api/slotting/runs?warehouseId=3"), &user, StatusCode::OK).await;
    assert_eq!(runs.as_array().unwrap().len(), 2);
}

#[actix_web::test]
async fn stale_moves_are_skipped_limits_and_coverage_hold_and_attributes_import() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let l = layout(&state).await;
    call(&app, test::TestRequest::post().uri("/api/velocity/run").set_json(json!({"warehouseId": 3})), &admin, StatusCode::OK).await;
    let run = || test::TestRequest::post().uri("/api/slotting/runs").set_json(json!({"warehouseId": 3}));

    // S1's stock at F3 changes after the run: the swap is skipped, no tasks
    let r = call(&app, run(), &admin, StatusCode::CREATED).await;
    let lead = r["proposed"][0]["id"].as_i64().unwrap();
    exec(&state, &format!("UPDATE lots SET item_qty = 4 WHERE storage_id = {} AND sku = 'S1'", l.f3)).await;
    let applied = call(&app, test::TestRequest::put().uri(&format!("/api/slotting/runs/{}/apply", r["id"])).set_json(json!({"moveIds": [lead]})), &admin, StatusCode::OK).await;
    for m in applied["proposed"].as_array().unwrap() {
        assert_eq!(m["status"], "SKIPPED");
        assert!(m["skipReason"].as_str().unwrap().contains("changed from 5 to 4"), "{m}");
    }
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM work_tasks WHERE ref_type = 'SLOTTING_MOVE'").await, 0);

    // A cancelled leg stops the swap
    let r = call(&app, run(), &admin, StatusCode::CREATED).await;
    let lead = r["proposed"][0]["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/slotting/runs/{}/apply", r["id"])).set_json(json!({"moveIds": [lead]})), &admin, StatusCode::OK).await;
    let t = open_tasks(&state, "S1").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{}/cancel", t[0].0)), &admin, StatusCode::OK).await;
    let after = call(&app, test::TestRequest::get().uri(&format!("/api/slotting/runs/{}", r["id"])), &admin, StatusCode::OK).await;
    assert!(after["proposed"].as_array().unwrap().iter().all(|m| m["status"] == "SKIPPED"), "{after}");
    assert_eq!(face_at(&state, l.face_s1).await, l.f3);

    // Limits: one move at most leaves no room for a swap
    exec(&state, "INSERT INTO settings (warehouse_id, name, value) VALUES (3, 'slotting_max_moves', '1')").await;
    state.reload_settings().await.unwrap();
    assert_eq!(call(&app, run(), &admin, StatusCode::CREATED).await["moves"], 0);
    // Too few travel costs: refused
    exec(&state, "UPDATE storage_space SET pick_sequence = NULL WHERE warehouse_id = 3 AND name IN ('F1', 'F2')").await;
    let refused = call(&app, run(), &admin, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("33%"), "{refused}");
    // Discarding a draft
    let drafts = scalar(&state, "SELECT id FROM slotting_runs WHERE status = 'DRAFT'").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/slotting/runs/{drafts}/discard")), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/slotting/runs/{drafts}/discard")), &admin, StatusCode::CONFLICT).await;

    // The CSV import: all or nothing
    let import = |csv: &str| test::TestRequest::post().uri("/api/slotting/location-attributes").set_json(json!({"warehouseId": 3, "csv": csv}));
    let bad = call(&app, import("location,level_height,slottable\nF1,12,maybe\nNOPE,1,true\n"), &admin, StatusCode::OK).await;
    assert_eq!((bad["updated"].as_i64(), bad["errors"].as_array().unwrap().len()), (Some(0), 2), "{bad}");
    let ok = call(&app, import("location,level_height,max_weight,slottable,pick_sequence\nF1,12,500,false,4\nF2,,,,5\n"), &admin, StatusCode::OK).await;
    assert_eq!(ok["updated"], 2);
    let (h, w, s, p): (Option<f64>, Option<f64>, bool, Option<i64>) =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT level_height, max_weight, slottable, pick_sequence FROM storage_space WHERE id = {}", l.f1))).fetch_one(&state.pool).await.unwrap();
    assert_eq!((h, w, s, p), (Some(12.0), Some(500.0), false, Some(4)));
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM storage_space WHERE name = 'F2' AND warehouse_id = 3 AND level_height IS NULL AND slottable AND pick_sequence = 5").await, 1);
    // The import is recorded against the user who ran it (issue #5)
    let admin_id = scalar(&state, &format!("SELECT id FROM users WHERE username = '{ADMIN_USERNAME}'")).await;
    assert_eq!(scalar(&state, &format!("SELECT updated_by FROM storage_space WHERE id = {}", l.f1)).await, admin_id);
}

#[actix_web::test]
async fn map_costs_measure_to_the_nearest_outbound_dock() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    layout(&state).await;
    exec(&state, "UPDATE storage_space SET map_x = 90, map_y = 40, map_width = 0, map_height = 0 WHERE warehouse_id = 3 AND name = 'F1'").await;
    let dock = exec(&state, "INSERT INTO docks (name, warehouse_id, direction, map_x, map_y, map_width, map_height) VALUES ('DX', 3, 'OUTBOUND', 100, 0, 0, 0)").await;
    exec(&state, "INSERT INTO docks (name, warehouse_id, direction, map_x, map_y, map_width, map_height) VALUES ('DI', 3, 'INBOUND', 90, 40, 0, 0)").await;
    let c = call(&app, test::TestRequest::get().uri("/api/slotting/coverage?warehouseId=3"), &admin, StatusCode::OK).await;
    assert_eq!(c["costMode"], "MAP");
    let f1 = c["locationCosts"].as_array().unwrap().iter().find(|x| x["name"] == "F1").unwrap();
    assert_eq!(f1["base"], 41.2, "to DX, not the inbound DI on top of it");
    let f2 = c["locationCosts"].as_array().unwrap().iter().find(|x| x["name"] == "F2").unwrap();
    assert!(f2["cost"].is_null(), "unmapped: no cost {f2}");
    // A low shelf costs more
    exec(&state, "UPDATE storage_space SET level_height = 4 WHERE warehouse_id = 3 AND name = 'F1'").await;
    let c = call(&app, test::TestRequest::get().uri("/api/slotting/coverage?warehouseId=3"), &admin, StatusCode::OK).await;
    let f1 = c["locationCosts"].as_array().unwrap().iter().find(|x| x["name"] == "F1").unwrap();
    assert_eq!((f1["goldenPenalty"].as_f64(), f1["cost"].as_f64(), f1["inGoldenZone"].as_bool()), (Some(40.0), Some(81.2), Some(false)));
    exec(&state, &format!("UPDATE docks SET active = false WHERE id = {dock}")).await;
}
