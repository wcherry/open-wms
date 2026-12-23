//! Group E step E3: space utilization (agent_docs/design.md §20.2).

use actix_web::http::StatusCode;
use actix_web::test;
use serde_json::{json, Value};

use super::harness::*;
use crate::common::AppState;

async fn exec(state: &AppState, sql: &str) -> i64 {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap().last_insert_rowid()
}

async fn scalar(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

fn group<'a>(u: &'a Value, key: &str) -> &'a Value {
    u["groups"].as_array().unwrap().iter().find(|g| g["key"] == key).unwrap_or_else(|| panic!("{key} in {u}"))
}

#[actix_web::test]
async fn utilization_counts_positions_cube_and_unknown_sizes_and_full_regions_raise_an_exception() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    // Warehouse 3 starts empty: two SPA locations of 2 positions and 1000 cube, one SPB of unknown size
    exec(&state, "UPDATE storage_space SET active = false WHERE warehouse_id = 3").await;
    exec(&state, "UPDATE lots SET active = false WHERE warehouse_id = 3").await;
    let mut ids = vec![];
    for (name, region, size) in [("SA1", "SPA", "10"), ("SA2", "SPA", "10"), ("SB1", "SPB", "0")] {
        ids.push(
            exec(
                &state,
                &format!(
                    "INSERT INTO storage_space (name, storage_region, space_type, scan_code, warehouse_id, shelf_width, shelf_height, shelf_depth, capacity)
                     VALUES ('{name}', '{region}', 'SHELF', '{name}', 3, {size}, {size}, {size}, 2)"
                ),
            )
            .await,
        );
    }
    exec(&state, "INSERT INTO items (sku, name, default_uom, default_uom_width, default_uom_height, default_uom_depth, default_uom_weight) VALUES ('SP1', 'Boxed', 'Each', 5, 5, 5, 2)").await;
    exec(&state, "INSERT INTO items (sku, name, default_uom) VALUES ('SP2', 'No size', 'Each')").await;
    // SA1: 2 pallets of SP1 (4 × 125 cube each): full by positions, 1000 of 1000 cube; SB1: 7 of SP2
    for (pallet, storage) in [(9101, ids[0]), (9102, ids[0])] {
        exec(&state, &format!("INSERT INTO pallets (id, scan_code, warehouse_id) VALUES ({pallet}, 'SP-{pallet}', 3)")).await;
        exec(&state, &format!("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id, pallet_id) VALUES ('STORED', 3, 'SP1', 4, {storage}, {pallet})")).await;
    }
    exec(&state, &format!("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id) VALUES ('STORED', 3, 'SP2', 7, {})", ids[2])).await;

    let u = expect_status(test::call_service(&app, test::TestRequest::get().uri("/api/space/utilization?warehouseId=3").insert_header(bearer(&user)).to_request()).await, StatusCode::OK).await;
    assert_eq!(u["groupBy"], "region");
    let a = group(&u, "SPA");
    assert_eq!((a["locations"].as_i64(), a["locationsEmpty"].as_i64(), a["positionsUsed"].as_i64(), a["positionsCapacity"].as_i64()), (Some(2), Some(1), Some(2), Some(4)));
    assert_eq!((a["positionsPct"].as_f64(), a["cubeUsed"].as_f64(), a["cubePct"].as_f64(), a["weightUsed"].as_f64()), (Some(50.0), Some(1000.0), Some(50.0), Some(16.0)));
    let b = group(&u, "SPB");
    assert_eq!((b["locationsUnknownSize"].as_i64(), b["cubeUnknownUnits"].as_i64(), b["weightUnknownUnits"].as_i64()), (Some(1), Some(7), Some(7)));
    assert!(b["cubePct"].is_null(), "{b}");
    assert_eq!(u["total"]["positionsUsed"], 2, "a lot without a pallet takes no position, as put-away counts it");
    let by_location = expect_status(test::call_service(&app, test::TestRequest::get().uri("/api/space/utilization?warehouseId=3&groupBy=location").insert_header(bearer(&user)).to_request()).await, StatusCode::OK).await;
    assert_eq!(by_location["locations"].as_array().unwrap().len(), 3);
    expect_status(test::call_service(&app, test::TestRequest::get().uri("/api/space/utilization?warehouseId=3&groupBy=bin").insert_header(bearer(&user)).to_request()).await, StatusCode::BAD_REQUEST).await;
    let csv = test::call_service(&app, test::TestRequest::get().uri("/api/space/utilization?warehouseId=3&format=csv").insert_header(bearer(&user)).to_request()).await;
    let body = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(body.starts_with("group,") && body.contains("\nSPA,2,1,0,4,2,50,2000,1000,50,0,16,0\n") && body.trim_end().ends_with(",7"), "{body}");

    // Snapshot: admin only; at 50 % nothing is nearly full
    let take = || test::TestRequest::post().uri("/api/space/snapshot").set_json(json!({"warehouseId": 3}));
    expect_status(test::call_service(&app, take().insert_header(bearer(&user)).to_request()).await, StatusCode::FORBIDDEN).await;
    let s = expect_status(test::call_service(&app, take().insert_header(bearer(&admin)).to_request()).await, StatusCode::OK).await;
    assert_eq!((s["rows"].as_i64(), s["alerts"].as_i64()), (Some(2), Some(0)));
    // Fill SA2 too: SPA is at 100 % by positions
    for pallet in [9103, 9104] {
        exec(&state, &format!("INSERT INTO pallets (id, scan_code, warehouse_id) VALUES ({pallet}, 'SP-{pallet}', 3)")).await;
        exec(&state, &format!("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id, pallet_id) VALUES ('STORED', 3, 'SP1', 1, {}, {pallet})", ids[1])).await;
    }
    let s = expect_status(test::call_service(&app, take().insert_header(bearer(&admin)).to_request()).await, StatusCode::OK).await;
    assert_eq!(s["alerts"], 1);
    let open = format!("SELECT COUNT(*) FROM exceptions WHERE code = 30 AND status = 'NEW' AND ref_id = {}", ids[0]);
    assert_eq!(scalar(&state, &open).await, 1, "referred to by the region's first location");
    let message: String = sqlx::query_scalar("SELECT message FROM exceptions WHERE code = 30 AND status = 'NEW'").fetch_one(&state.pool).await.unwrap();
    assert!(message.contains("Region SPA") && message.contains("100% of positions"), "{message}");
    // Retaken today: one day of history, not two; raised once
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM space_snapshots WHERE warehouse_id = 3").await, 2);
    expect_status(test::call_service(&app, take().insert_header(bearer(&admin)).to_request()).await, StatusCode::OK).await;
    assert_eq!(scalar(&state, &open).await, 1);
    // History: yesterday's (made up) and today's
    exec(&state, "INSERT INTO space_snapshots (snapshot_on, warehouse_id, storage_region, space_type, locations, positions_capacity, positions_used, cube_capacity, cube_used)
                  VALUES (date('now', '-1 day'), 3, 'SPA', 'SHELF', 2, 4, 1, 1000, 250)").await;
    let h = expect_status(test::call_service(&app, test::TestRequest::get().uri("/api/space/history?warehouseId=3&region=SPA").insert_header(bearer(&user)).to_request()).await, StatusCode::OK).await;
    let h = h.as_array().unwrap();
    assert_eq!(h.len(), 2);
    assert_eq!((h[0]["positionsPct"].as_f64(), h[0]["cubePct"].as_f64()), (Some(25.0), Some(25.0)));
    assert_eq!(h[1]["positionsPct"], 100.0);
    // Emptied: the exception resolves itself at the next snapshot
    exec(&state, "UPDATE lots SET active = false WHERE warehouse_id = 3").await;
    expect_status(test::call_service(&app, take().insert_header(bearer(&admin)).to_request()).await, StatusCode::OK).await;
    assert_eq!(scalar(&state, &open).await, 0);
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM exceptions WHERE code = 30 AND status = 'RESOLVED'").await, 1);
}
