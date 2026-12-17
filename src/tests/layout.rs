//! The warehouse layout (agent_docs/design.md §25): the old floor map moved into a published
//! version, drafts, the check, publishing generated locations, and refusing to strand stock.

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

/// A rack run of 50 bays × 5 levels × 4 positions: 1,000 locations.
fn rack(key: &str, x: i64, y: i64, template: &str) -> Value {
    json!({
        "objectKey": key, "kind": "RACK_RUN", "name": format!("Run {key}"), "x": x, "y": y, "rotation": 0,
        "width": 50 * 2700, "depth": 1100, "height": 7500, "region": "Bulk",
        "props": {"bays": 50, "levels": 5, "positions": 4, "aisle": key, "namingTemplate": template}
    })
}

fn save(revision: &Value, floor: (i64, i64), objects: Value) -> Value {
    json!({"revision": revision, "units": "FT", "floorWidth": floor.0, "floorDepth": floor.1, "objects": objects})
}

async fn active_generated(state: &AppState, warehouse: i64) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM storage_space WHERE warehouse_id = ? AND layout_object_key IS NOT NULL AND active")
        .bind(warehouse)
        .fetch_one(&state.pool)
        .await
        .unwrap()
}

#[actix_web::test]
async fn the_old_floor_map_becomes_a_published_layout() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let versions = call(&app, test::TestRequest::get().uri("/api/warehouses/1/layouts"), &user, StatusCode::OK).await;
    let versions = versions.as_array().unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!((versions[0]["version"].as_i64(), versions[0]["status"].as_str(), versions[0]["units"].as_str()), (Some(1), Some("PUBLISHED"), Some("FT")));
    // The map was 1200 × 720 inches.
    assert_eq!((versions[0]["floorWidth"].as_i64(), versions[0]["floorDepth"].as_i64()), (Some(30_480), Some(18_288)));

    let id = versions[0]["id"].as_i64().unwrap();
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/layouts/{id}")), &user, StatusCode::OK).await;
    let objects = detail["objects"].as_array().unwrap();
    let fresh = objects.iter().find(|o| o["name"] == "Fresh Veggies").unwrap();
    assert_eq!((fresh["kind"].as_str(), fresh["x"].as_i64(), fresh["width"].as_i64()), (Some("SPACE"), Some(1524), Some(6096)));
    assert_eq!(fresh["props"]["storageId"], 1);
    assert_eq!(objects.iter().filter(|o| o["kind"] == "DOCK_DOOR").count(), 4);

    // The old map reads the same as before.
    let map = call(&app, test::TestRequest::get().uri("/api/warehouses/1/layout"), &user, StatusCode::OK).await;
    assert_eq!((map["layoutWidth"].as_i64(), map["layoutHeight"].as_i64(), map["layoutVersionId"].as_i64()), (Some(1200), Some(720), Some(id)));
    // And a warehouse without a map has no layout.
    let none = call(&app, test::TestRequest::get().uri("/api/warehouses/3/layouts"), &user, StatusCode::OK).await;
    assert_eq!(none, json!([]));
}

#[actix_web::test]
async fn a_draft_is_opened_saved_and_discarded_by_admins_only() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    call(&app, test::TestRequest::post().uri("/api/warehouses/1/layouts/draft"), &user, StatusCode::FORBIDDEN).await;
    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/1/layouts/draft"), &admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    assert_eq!((draft["version"]["status"].as_str(), draft["version"]["version"].as_i64()), (Some("DRAFT"), Some(2)));
    assert_eq!(draft["objects"].as_array().unwrap().len(), 7, "a copy of the published version");
    call(&app, test::TestRequest::post().uri("/api/warehouses/1/layouts/draft"), &admin, StatusCode::CONFLICT).await;

    let mut objects = draft["objects"].clone();
    objects.as_array_mut().unwrap().push(json!({"objectKey": "wall", "kind": "WALL", "x": 0, "y": 0, "width": 1000, "depth": 200}));
    let saved = call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&draft["version"]["revision"], (30_480, 18_288), objects.clone())), &admin, StatusCode::OK).await;
    assert_eq!(saved["version"]["revision"], 1);
    assert_eq!(saved["objects"].as_array().unwrap().len(), 8);
    // A save from the old revision would overwrite someone else's: refused.
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(0), (30_480, 18_288), objects.clone())), &admin, StatusCode::CONFLICT).await;
    // Bad objects are refused outright.
    let bad = json!([{"objectKey": "x", "kind": "SPACESHIP", "x": 0, "y": 0, "width": 1, "depth": 1}]);
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(1), (30_480, 18_288), bad)), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(1), (30_480, 18_288), objects)), &user, StatusCode::FORBIDDEN).await;

    call(&app, test::TestRequest::delete().uri(&format!("/api/layouts/{id}")), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::get().uri(&format!("/api/layouts/{id}")), &admin, StatusCode::NOT_FOUND).await;
    // The published version can't be discarded or edited.
    let published = call(&app, test::TestRequest::get().uri("/api/warehouses/1/layouts"), &admin, StatusCode::OK).await[0]["id"].as_i64().unwrap();
    call(&app, test::TestRequest::delete().uri(&format!("/api/layouts/{published}")), &admin, StatusCode::CONFLICT).await;
}

#[actix_web::test]
async fn drawing_a_rack_run_creates_its_locations_and_republishing_keeps_them() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    // San Jose has no layout: the draft starts with an empty 100 × 60 ft floor.
    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft"), &admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    assert_eq!((draft["version"]["floorWidth"].as_i64(), draft["objects"].as_array().unwrap().len()), (Some(30_480), 0));
    let floor = (150_000, 40_000);
    let objects = json!([
        rack("C", 1000, 1000, "{aisle}-{bay:02}-{level}{pos}"),
        {"objectKey": "aisle-c", "kind": "AISLE", "name": "Aisle C", "x": 1000, "y": 2100, "width": 135_000, "depth": 3500},
        {"objectKey": "xd", "kind": "STAGING_LANE", "name": "XD-1", "x": 1000, "y": 30_000, "width": 4000, "depth": 1500, "props": {"capacity": 6}},
    ]);
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(0), floor, objects)), &admin, StatusCode::OK).await;

    let checked = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/check")), &admin, StatusCode::OK).await;
    assert_eq!(checked["problems"], json!([]));
    assert_eq!(checked["diff"]["added"].as_array().unwrap().len(), 1001);
    assert_eq!(checked["canPublish"], true);
    assert_eq!(active_generated(&state, 3).await, 0, "the check changes nothing");

    let published = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), &admin, StatusCode::OK).await;
    assert_eq!((published["added"].as_i64(), published["changed"].as_i64(), published["removed"].as_i64()), (Some(1001), Some(0), Some(0)));
    assert_eq!(published["version"]["status"], "PUBLISHED");
    assert_eq!(active_generated(&state, 3).await, 1001);
    let (loc_id, scan, region, space_type, capacity_type): (i64, String, String, String, String) = sqlx::query_as(
        "SELECT id, scan_code, storage_region, space_type, capacity_type FROM storage_space WHERE warehouse_id = 3 AND name = 'C-07-3B'",
    )
    .fetch_one(&state.pool)
    .await
    .unwrap();
    assert_eq!((scan.as_str(), region.as_str(), space_type.as_str(), capacity_type.as_str()), ("C-07-3B", "Bulk", "RACK", "PALLET"));
    let lane: String = sqlx::query_scalar("SELECT space_type FROM storage_space WHERE warehouse_id = 3 AND name = 'XD-1'").fetch_one(&state.pool).await.unwrap();
    assert_eq!(lane, "CROSS_DOCK");

    // Generated locations belong to the layout: no hand edits.
    let edit = json!({"name": "Renamed", "spaceType": "RACK", "scanCode": "X", "warehouseId": 3, "shelfWidth": 1.0, "shelfHeight": 1.0, "shelfDepth": 1.0});
    call(&app, test::TestRequest::put().uri(&format!("/api/warehouses/3/storage/{loc_id}")).set_json(edit), &admin, StatusCode::BAD_REQUEST).await;

    // A new draft moves the run and changes the naming: same rows, new names and positions.
    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft"), &admin, StatusCode::OK).await;
    let id2 = draft["version"]["id"].as_i64().unwrap();
    let objects = json!([
        rack("C", 1000, 5000, "{aisle}{bay:02}{level}{pos}"),
        {"objectKey": "aisle-c", "kind": "AISLE", "name": "Aisle C", "x": 1000, "y": 6100, "width": 135_000, "depth": 3500},
        {"objectKey": "xd", "kind": "STAGING_LANE", "name": "XD-1", "x": 1000, "y": 30_000, "width": 4000, "depth": 1500, "props": {"capacity": 6}},
    ]);
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id2}/objects")).set_json(save(&draft["version"]["revision"], floor, objects)), &admin, StatusCode::OK).await;
    let again = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id2}/publish")), &admin, StatusCode::OK).await;
    assert_eq!((again["added"].as_i64(), again["changed"].as_i64(), again["removed"].as_i64()), (Some(0), Some(1000), Some(0)));
    let renamed: String = sqlx::query_scalar("SELECT name FROM storage_space WHERE id = ?").bind(loc_id).fetch_one(&state.pool).await.unwrap();
    assert_eq!(renamed, "C073B");
    let versions = call(&app, test::TestRequest::get().uri("/api/warehouses/3/layouts"), &admin, StatusCode::OK).await;
    let statuses: Vec<&str> = versions.as_array().unwrap().iter().map(|v| v["status"].as_str().unwrap()).collect();
    assert_eq!(statuses, ["PUBLISHED", "ARCHIVED"]);
}

#[actix_web::test]
async fn removing_a_location_that_holds_stock_is_refused() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let small = |bays: i64| json!([{
        "objectKey": "r", "kind": "RACK_RUN", "name": "Run R", "x": 1000, "y": 1000, "width": bays * 2700, "depth": 1100, "height": 3000,
        "props": {"bays": bays, "levels": 1, "positions": 1, "namingTemplate": "R-{bay}"}
    }]);
    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft"), &admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(0), (30_480, 18_288), small(8))), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), &admin, StatusCode::OK).await;

    // Stock goes into bay 7.
    let bay = |n: &str| sqlx::query_scalar::<_, i64>("SELECT id FROM storage_space WHERE warehouse_id = 3 AND name = ?").bind(n.to_string()).fetch_one(&state.pool);
    let (bay7, bay8, bay6) = (bay("R-7").await.unwrap(), bay("R-8").await.unwrap(), bay("R-6").await.unwrap());
    sqlx::query("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id) VALUES ('STORED', 3, '1000-1000-01', 10, ?)").bind(bay7).execute(&state.pool).await.unwrap();
    sqlx::query("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id) VALUES ('STORED', 3, '1000-1000-01', 5, ?)").bind(bay7).execute(&state.pool).await.unwrap();
    // Shipped stock doesn't count.
    sqlx::query("INSERT INTO lots (status, warehouse_id, sku, item_qty, storage_id) VALUES ('SHIPPED', 3, '1000-1000-01', 5, ?)").bind(bay6).execute(&state.pool).await.unwrap();

    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft"), &admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&draft["version"]["revision"], (30_480, 18_288), small(5))), &admin, StatusCode::OK).await;
    let checked = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/check")), &admin, StatusCode::OK).await;
    assert_eq!(checked["canPublish"], false);
    let removed = checked["diff"]["removed"].as_array().unwrap();
    assert_eq!(removed.len(), 3);
    let r7 = removed.iter().find(|r| r["name"] == "R-7").unwrap();
    assert_eq!(r7["inUse"], json!(["2 lots"]));
    assert_eq!(removed.iter().find(|r| r["name"] == "R-6").unwrap()["inUse"], json!([]));

    let refused = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), &admin, StatusCode::CONFLICT).await;
    assert!(refused["message"].as_str().unwrap().contains("R-7 (2 lots)"), "{refused}");
    assert_eq!(active_generated(&state, 3).await, 8, "nothing changed");

    // Keep bay 7 and the rest can go: bays 6 and 8 are retired, keeping their rows.
    sqlx::query("UPDATE lots SET storage_id = NULL WHERE storage_id = ?").bind(bay7).execute(&state.pool).await.unwrap();
    let published = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), &admin, StatusCode::OK).await;
    assert_eq!(published["removed"], 3);
    let active: bool = sqlx::query_scalar("SELECT active FROM storage_space WHERE id = ?").bind(bay8).fetch_one(&state.pool).await.unwrap();
    assert!(!active);

    // Rolling back through a draft of version 1 brings the same rows back.
    let first = call(&app, test::TestRequest::get().uri("/api/warehouses/3/layouts"), &admin, StatusCode::OK).await;
    let v1 = first.as_array().unwrap().iter().find(|v| v["version"] == 1).unwrap()["id"].as_i64().unwrap();
    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft").set_json(json!({"fromVersionId": v1})), &admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    let back = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), &admin, StatusCode::OK).await;
    assert_eq!(back["added"], 3);
    let active: bool = sqlx::query_scalar("SELECT active FROM storage_space WHERE id = ?").bind(bay8).fetch_one(&state.pool).await.unwrap();
    assert!(active, "bay 8 came back as the same row");
}

#[actix_web::test]
async fn a_layout_with_problems_is_not_published() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft"), &admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    let objects = json!([
        {"objectKey": "r", "kind": "RACK_RUN", "name": "Run R", "x": 1000, "y": 1000, "width": 5400, "depth": 1100, "height": 3000,
         "props": {"bays": 2, "levels": 1, "positions": 1}},
        {"objectKey": "c", "kind": "COLUMN", "x": 2000, "y": 1500, "width": 400, "depth": 400},
        {"objectKey": "d", "kind": "DOCK_DOOR", "name": "Door", "x": 10_000, "y": 17_288, "width": 3000, "depth": 1000},
    ]);
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(0), (30_480, 18_288), objects)), &admin, StatusCode::OK).await;
    let checked = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/check")), &admin, StatusCode::OK).await;
    let codes: Vec<&str> = checked["problems"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    for code in ["NO_NAMING_TEMPLATE", "OVERLAP", "UNLINKED_DOCK"] {
        assert!(codes.contains(&code), "{code} missing from {codes:?}");
    }
    let refused = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), &admin, StatusCode::BAD_REQUEST).await;
    assert!(refused["message"].as_str().unwrap().contains("problems"), "{refused}");
    assert_eq!(active_generated(&state, 3).await, 0);
}

#[actix_web::test]
async fn publishing_places_linked_docks_and_tells_webhooks() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    sqlx::query("INSERT INTO integration_webhooks (name, url, events, secret) VALUES ('ERP', 'http://127.0.0.1:9/hook', 'layout.published', 's')")
        .execute(&state.pool)
        .await
        .unwrap();
    let dock: i64 = sqlx::query_scalar("INSERT INTO docks (name, warehouse_id) VALUES ('D1', 3) RETURNING id").fetch_one(&state.pool).await.unwrap();

    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft"), &admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    let objects = json!([{"objectKey": "d", "kind": "DOCK_DOOR", "name": "Door 1", "x": 2540, "y": 17_288, "width": 2540, "depth": 1000, "props": {"dockId": dock}}]);
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(0), (30_480, 18_288), objects)), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), &admin, StatusCode::OK).await;

    let placed: (i64, i64, String) = sqlx::query_as("SELECT map_x, map_width, layout_object_key FROM docks WHERE id = ?").bind(dock).fetch_one(&state.pool).await.unwrap();
    assert_eq!(placed, (100, 100, "d".to_string()), "inches on the old map");

    let mut queued = 0;
    for _ in 0..50 {
        queued = sqlx::query_scalar("SELECT COUNT(*) FROM integration_outbox WHERE event = 'layout.published'").fetch_one(&state.pool).await.unwrap();
        if queued > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(queued, 1);
}

#[actix_web::test]
async fn layouts_export_import_and_templates() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let published = call(&app, test::TestRequest::get().uri("/api/warehouses/1/layouts"), &admin, StatusCode::OK).await[0]["id"].as_i64().unwrap();
    let export = call(&app, test::TestRequest::get().uri(&format!("/api/layouts/{published}/export")), &admin, StatusCode::OK).await;
    assert_eq!((export["format"].as_str(), export["objects"].as_array().unwrap().len()), (Some("open-wms-layout"), 7));

    let imported = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/import").set_json(&export), &admin, StatusCode::OK).await;
    assert_eq!(imported["version"]["status"], "DRAFT");
    let objects = imported["objects"].as_array().unwrap();
    assert!(objects.iter().all(|o| o["props"].get("dockId").is_none() && o["props"].get("storageId").is_none()));
    let old_keys: Vec<&Value> = export["objects"].as_array().unwrap().iter().map(|o| &o["objectKey"]).collect();
    assert!(objects.iter().all(|o| !old_keys.contains(&&o["objectKey"])), "imported objects get new keys");
    call(&app, test::TestRequest::post().uri("/api/warehouses/2/layouts/import").set_json(json!({"format": "other", "formatVersion": 1, "units": "FT", "floorWidth": 1, "floorDepth": 1, "objects": []})), &admin, StatusCode::BAD_REQUEST).await;
    // A warehouse has one draft at a time.
    call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/import").set_json(&export), &admin, StatusCode::CONFLICT).await;

    let template = json!({"name": "Standard run", "kind": "RACK_RUN", "width": 54_000, "depth": 1100, "height": 7500, "props": {"bays": 20, "levels": 5, "positions": 2, "dockId": 3}});
    call(&app, test::TestRequest::post().uri("/api/warehouses/1/layout-templates").set_json(&template), &admin, StatusCode::OK).await;
    call(&app, test::TestRequest::post().uri("/api/warehouses/1/layout-templates").set_json(&template), &admin, StatusCode::CONFLICT).await;
    let templates = call(&app, test::TestRequest::get().uri("/api/warehouses/1/layout-templates"), &admin, StatusCode::OK).await;
    assert_eq!(templates[0]["props"], json!({"bays": 20, "levels": 5, "positions": 2}));
    let tid = templates[0]["id"].as_i64().unwrap();
    let user = login_user(&app).await;
    call(&app, test::TestRequest::delete().uri(&format!("/api/layout-templates/{tid}")), &user, StatusCode::FORBIDDEN).await;
    call(&app, test::TestRequest::delete().uri(&format!("/api/layout-templates/{tid}")), &admin, StatusCode::OK).await;
}

#[actix_web::test]
async fn the_floor_size_endpoint_still_works_but_wont_cut_off_objects() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    // Dry Goods ends at x = 960 inches on Fresno's map.
    call(&app, test::TestRequest::put().uri("/api/warehouses/1/layout").set_json(json!({"layoutWidth": 900, "layoutHeight": 720})), &admin, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::put().uri("/api/warehouses/1/layout").set_json(json!({"layoutWidth": 1300, "layoutHeight": 720})), &admin, StatusCode::OK).await;
    let map = call(&app, test::TestRequest::get().uri("/api/warehouses/1/layout"), &admin, StatusCode::OK).await;
    assert_eq!(map["layoutWidth"], 1300);
}

/// Publishes a four-bay rack (R-1 … R-4, two pallet places each, kept at 70°) in San Jose and
/// returns the location ids by bay.
async fn four_bays(app: &(impl Service<actix_http::Request, Response = ServiceResponse<impl MessageBody>, Error = actix_web::Error>), state: &AppState, admin: &str) -> Vec<i64> {
    let draft = call(app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft"), admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    let objects = json!([{
        "objectKey": "r", "kind": "RACK_RUN", "name": "Run R", "x": 1000, "y": 1000, "width": 4 * 2700, "depth": 1100, "height": 3000,
        "props": {"bays": 4, "levels": 1, "positions": 1, "capacity": 2, "temperature": 70, "namingTemplate": "R-{bay}"}
    }]);
    call(app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(0), (30_480, 18_288), objects)), admin, StatusCode::OK).await;
    call(app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), admin, StatusCode::OK).await;
    let mut ids = Vec::new();
    for bay in 1..=4 {
        ids.push(sqlx::query_scalar("SELECT id FROM storage_space WHERE warehouse_id = 3 AND name = ?").bind(format!("R-{bay}")).fetch_one(&state.pool).await.unwrap());
    }
    ids
}

async fn stock(state: &AppState, storage: i64, sku: &str, qty: i64, best_by_days: Option<i64>) -> i64 {
    let pallet: i64 = sqlx::query_scalar("INSERT INTO pallets (warehouse_id) VALUES (3) RETURNING id").fetch_one(&state.pool).await.unwrap();
    sqlx::query_scalar(
        "INSERT INTO lots (status, warehouse_id, sku, item_qty, pallet_id, storage_id, item_best_by_date)
         VALUES ('STORED', 3, ?, ?, ?, ?, CASE WHEN ? IS NULL THEN NULL ELSE datetime('now', ? || ' days') END) RETURNING id",
    )
    .bind(sku)
    .bind(qty)
    .bind(pallet)
    .bind(storage)
    .bind(best_by_days)
    .bind(best_by_days.map(|d| format!("{d:+}")))
    .fetch_one(&state.pool)
    .await
    .unwrap()
}

fn location<'a>(overlay: &'a Value, storage: i64) -> &'a Value {
    overlay["locations"].as_array().unwrap().iter().find(|l| l["storageId"] == storage).unwrap_or_else(|| panic!("{storage} missing from {overlay}"))
}

#[actix_web::test]
async fn overlays_show_each_locations_numbers_and_roll_them_up_per_object() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let bays = four_bays(&app, &state, &admin).await;
    let overlay = |kind: &str| format!("/api/warehouses/3/layout/overlay?kind={kind}");

    // Bay 1: two pallets (full), one expiring in 3 days and one expired yesterday. Bay 2: one
    // pallet of a dry item. Bay 3 and 4: empty.
    let expiring = stock(&state, bays[0], "1000-1000-01", 10, Some(3)).await;
    stock(&state, bays[0], "1000-1000-01", 4, Some(-1)).await;
    let dry = stock(&state, bays[1], "2000-0001-01", 20, None).await;

    let occ = call(&app, test::TestRequest::get().uri(&overlay("occupancy")), &user, StatusCode::OK).await;
    assert_eq!((occ["kind"].as_str(), occ["unit"].as_str()), (Some("OCCUPANCY"), Some("%")));
    assert_eq!((location(&occ, bays[0])["value"].as_f64(), location(&occ, bays[0])["level"].as_str()), (Some(100.0), Some("ALERT")));
    assert_eq!((location(&occ, bays[1])["value"].as_f64(), location(&occ, bays[1])["level"].as_str()), (Some(50.0), Some("OK")));
    assert_eq!(location(&occ, bays[2])["label"], "Empty");
    assert_eq!(location(&occ, bays[2])["slot"], json!({"bay": 3, "level": 1, "position": 1}));
    let run = occ["objects"].as_array().unwrap().iter().find(|o| o["objectKey"] == "r").unwrap();
    assert_eq!((run["value"].as_f64(), run["locations"].as_i64(), run["level"].as_str()), (Some(37.5), Some(4), Some("OK")));
    assert_eq!(run["label"], "3 of 8 pallet places used");
    // Fresno's hand-made locations roll up to their SPACE objects.
    let fresno = call(&app, test::TestRequest::get().uri("/api/warehouses/1/layout/overlay?kind=OCCUPANCY"), &user, StatusCode::OK).await;
    assert!(fresno["locations"].as_array().unwrap().iter().any(|l| l["name"] == "Fresh Veggies" && l["objectKey"].is_string()));

    let exp = call(&app, test::TestRequest::get().uri(&overlay("EXPIRY")), &user, StatusCode::OK).await;
    assert_eq!((location(&exp, bays[0])["value"].as_f64(), location(&exp, bays[0])["level"].as_str()), (Some(-1.0), Some("ALERT")));
    assert_eq!(exp["locations"].as_array().unwrap().len(), 1, "only locations with dated stock");

    // Activity: picks from the ledger in the period.
    for (lot, days_ago) in [(expiring, 0), (expiring, 3), (dry, 0)] {
        sqlx::query(
            "INSERT INTO inventory_transactions (warehouse_id, txn_type, sku, lot_id, qty, qty_delta, from_storage_id, created_at)
             SELECT 3, 'PICK', sku, id, 1, -2, storage_id, datetime('now', ?) FROM lots WHERE id = ?",
        )
        .bind(format!("-{days_ago} days"))
        .bind(lot)
        .execute(&state.pool)
        .await
        .unwrap();
    }
    let day = call(&app, test::TestRequest::get().uri(&overlay("ACTIVITY")), &user, StatusCode::OK).await;
    assert_eq!((day["period"].as_str(), location(&day, bays[0])["value"].as_f64()), (Some("24h"), Some(1.0)));
    let week = call(&app, test::TestRequest::get().uri(&format!("{}&period=7d", overlay("ACTIVITY"))), &user, StatusCode::OK).await;
    assert_eq!(location(&week, bays[0])["label"], "2 picks, 4 units");
    assert_eq!(week["max"], 2.0);
    call(&app, test::TestRequest::get().uri(&format!("{}&period=1y", overlay("ACTIVITY"))), &user, StatusCode::BAD_REQUEST).await;

    // Tasks and exceptions: an open move out of bay 3, an expiry exception on bay 1's lot.
    sqlx::query("INSERT INTO work_tasks (warehouse_id, kind, status, from_storage_id, to_storage_id) VALUES (3, 'MOVE', 'OPEN', ?, ?)")
        .bind(bays[2]).bind(bays[3]).execute(&state.pool).await.unwrap();
    sqlx::query("INSERT INTO work_tasks (warehouse_id, kind, status, from_storage_id) VALUES (3, 'MOVE', 'DONE', ?)").bind(bays[2]).execute(&state.pool).await.unwrap();
    sqlx::query("INSERT INTO exceptions (warehouse_id, status, level, code, ref_id, message) VALUES (3, 'NEW', 0, 1, ?, 'expired')")
        .bind(expiring).execute(&state.pool).await.unwrap();
    let tasks = call(&app, test::TestRequest::get().uri(&overlay("TASKS")), &user, StatusCode::OK).await;
    assert_eq!((location(&tasks, bays[2])["label"].as_str(), location(&tasks, bays[2])["level"].as_str()), (Some("1 open task"), Some("OK")));
    assert_eq!(location(&tasks, bays[3])["value"], 1.0, "the move's destination too");
    assert_eq!((location(&tasks, bays[0])["label"].as_str(), location(&tasks, bays[0])["level"].as_str()), (Some("1 exception"), Some("ALERT")));

    // Holds: a location hold on bay 2.
    sqlx::query("INSERT INTO inventory_holds (scope_type, scope_id, warehouse_id, reason) VALUES ('LOCATION', ?, 3, 'DAMAGE')").bind(bays[1]).execute(&state.pool).await.unwrap();
    let holds = call(&app, test::TestRequest::get().uri(&overlay("HOLDS")), &user, StatusCode::OK).await;
    assert_eq!(holds["locations"].as_array().unwrap().len(), 1);
    assert_eq!(location(&holds, bays[1])["label"], "1 lot on hold: DAMAGE");

    // Temperature: berries (32–40°) in a 70° rack; the dry item has no range.
    let temp = call(&app, test::TestRequest::get().uri(&overlay("TEMPERATURE")), &user, StatusCode::OK).await;
    assert_eq!(temp["locations"].as_array().unwrap().len(), 1);
    assert_eq!(location(&temp, bays[0])["value"], 2.0);

    // Value: item cost × quantity; only with VIEW_FINANCIALS.
    sqlx::query("UPDATE items SET unit_cost = 2.5 WHERE sku = '2000-0001-01'").execute(&state.pool).await.unwrap();
    call(&app, test::TestRequest::get().uri(&overlay("VALUE")), &user, StatusCode::FORBIDDEN).await;
    let value = call(&app, test::TestRequest::get().uri(&overlay("value")), &admin, StatusCode::OK).await;
    assert_eq!(location(&value, bays[1])["value"], 50.0);

    // Replenishment: a pick face on bay 2 holding 20 of max 40 (min 25).
    sqlx::query("INSERT INTO pick_faces (warehouse_id, storage_id, sku, min_qty, max_qty) VALUES (3, ?, '2000-0001-01', 25, 40)").bind(bays[1]).execute(&state.pool).await.unwrap();
    let faces = call(&app, test::TestRequest::get().uri(&overlay("REPLENISHMENT")), &user, StatusCode::OK).await;
    assert_eq!((location(&faces, bays[1])["value"].as_f64(), location(&faces, bays[1])["level"].as_str()), (Some(50.0), Some("WARN")));

    call(&app, test::TestRequest::get().uri(&overlay("weather")), &user, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::get().uri("/api/warehouses/99/layout/overlay?kind=OCCUPANCY"), &user, StatusCode::NOT_FOUND).await;
}

/// Two rack runs, each facing its own aisle, the aisles joined by cross aisles at both ends.
fn two_aisles() -> Value {
    let run = |key: &str, y: i64, prefix: &str| json!({
        "objectKey": key, "kind": "RACK_RUN", "name": format!("Run {prefix}"), "x": 3000, "y": y, "width": 10 * 2700, "depth": 1100,
        "height": 3000, "props": {"bays": 10, "levels": 2, "positions": 1, "namingTemplate": format!("{prefix}-{{bay:02}}-{{level}}")}
    });
    let aisle = |key: &str, x: i64, y: i64, w: i64, d: i64| json!({"objectKey": key, "kind": "AISLE", "name": key, "x": x, "y": y, "width": w, "depth": d});
    json!([
        run("a", 1000, "A"),
        aisle("top", 0, 2100, 33_000, 3000),
        run("b", 12_000, "B"),
        aisle("bottom", 0, 13_100, 33_000, 3000),
        aisle("left", 0, 2100, 3000, 14_000),
        aisle("right", 30_000, 2100, 3000, 14_000),
    ])
}

async fn storage_id(state: &AppState, name: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM storage_space WHERE warehouse_id = 3 AND name = ? AND active").bind(name).fetch_one(&state.pool).await.unwrap()
}

#[actix_web::test]
async fn publishing_fills_the_walk_order_and_routes_follow_the_aisles() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;

    let draft = call(&app, test::TestRequest::post().uri("/api/warehouses/3/layouts/draft"), &admin, StatusCode::OK).await;
    let id = draft["version"]["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/layouts/{id}/objects")).set_json(save(&json!(0), (40_000, 20_000), two_aisles())), &admin, StatusCode::OK).await;
    let checked = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/check")), &admin, StatusCode::OK).await;
    assert_eq!(checked["problems"], json!([]));
    let published = call(&app, test::TestRequest::post().uri(&format!("/api/layouts/{id}/publish")), &admin, StatusCode::OK).await;
    assert_eq!(published["walkOrder"], 40);

    // The serpentine: along the top aisle from the corner, lower level first, then back along the bottom one.
    let order: Vec<String> = sqlx::query_scalar("SELECT name FROM storage_space WHERE warehouse_id = 3 AND active AND pick_sequence IS NOT NULL ORDER BY pick_sequence")
        .fetch_all(&state.pool)
        .await
        .unwrap();
    assert_eq!(order.len(), 40);
    assert_eq!(&order[..3], ["A-01-1", "A-01-2", "A-02-1"]);
    assert_eq!(&order[19..22], ["A-10-2", "B-10-1", "B-10-2"]);
    assert_eq!(order[39], "B-01-2");

    // A route over four corners, against the old walk order by name (no pick sequence)
    sqlx::query("UPDATE storage_space SET pick_sequence = NULL WHERE warehouse_id = 3").execute(&state.pool).await.unwrap();
    let mut corners = Vec::new();
    for name in ["A-10-1", "B-01-1", "A-01-1", "B-10-1"] {
        corners.push(storage_id(&state, name).await);
    }
    let url = "/api/warehouses/3/layout/route";
    let route = call(&app, test::TestRequest::post().uri(url).set_json(json!({"storageIds": corners})), &admin, StatusCode::OK).await;
    let names: Vec<&str> = route["stops"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap()).collect();
    // By name: A-01 → A-10 (24,300 + 1,500 in and out) → B-01 (round a cross aisle: 27,150 + 11,000 + 2,850 + 3,000) → B-10
    assert_eq!(route["walkOrderLength"], 27_300 + 44_000 + 27_300);
    // Walked: down the left cross aisle to B-01, along to B-10, up the right one to A-10
    assert_eq!(names, ["A-01-1", "B-01-1", "B-10-1", "A-10-1"]);
    assert_eq!(route["length"], 19_700 + 27_300 + 19_700);
    assert_eq!(route["usesAisles"], true);
    let path = route["path"].as_array().unwrap();
    assert_eq!((&path[0], &path[1]), (&json!([4350, 2100]), &json!([4350, 3600])));
    assert!(path.contains(&json!([1500, 3600])) && path.contains(&json!([1500, 14_600])), "{path:?}");
    assert_eq!(path.last().unwrap(), &json!([28_650, 2100]));

    // Tasks at a location are one stop; a wave routes its open tasks.
    let wave: i64 = sqlx::query_scalar("INSERT INTO waves (warehouse_id, name, status) VALUES (3, 'W1', 'RELEASED') RETURNING id").fetch_one(&state.pool).await.unwrap();
    let mut tasks = Vec::new();
    for (storage, status) in [(corners[0], "OPEN"), (corners[0], "ASSIGNED"), (corners[1], "OPEN"), (corners[2], "DONE")] {
        tasks.push(
            sqlx::query_scalar::<_, i64>("INSERT INTO work_tasks (warehouse_id, kind, status, from_storage_id, wave_id) VALUES (3, 'PICK', ?, ?, ?) RETURNING id")
                .bind(status)
                .bind(storage)
                .bind(wave)
                .fetch_one(&state.pool)
                .await
                .unwrap(),
        );
    }
    let by_wave = call(&app, test::TestRequest::post().uri(url).set_json(json!({"waveId": wave})), &admin, StatusCode::OK).await;
    let stops = by_wave["stops"].as_array().unwrap();
    assert_eq!(stops.len(), 2, "the done task's location isn't visited");
    let a10 = stops.iter().find(|s| s["storageId"] == corners[0]).unwrap();
    assert_eq!(a10["taskIds"], json!([tasks[0], tasks[1]]));
    let by_task = call(&app, test::TestRequest::post().uri(url).set_json(json!({"taskIds": [tasks[2]]})), &admin, StatusCode::OK).await;
    assert_eq!((by_task["stops"][0]["name"].as_str(), by_task["length"].as_i64()), (Some("B-01-1"), Some(0)));

    // Only one of the three; tasks and locations must be in the warehouse; floor work only.
    call(&app, test::TestRequest::post().uri(url).set_json(json!({"waveId": wave, "taskIds": []})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::post().uri(url).set_json(json!({})), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::post().uri(url).set_json(json!({"taskIds": [999_999]})), &admin, StatusCode::NOT_FOUND).await;
    call(&app, test::TestRequest::post().uri("/api/warehouses/1/layout/route").set_json(json!({"storageIds": [corners[0]]})), &admin, StatusCode::NOT_FOUND).await;
    sqlx::query("UPDATE workers SET active = false WHERE user_id = 2").execute(&state.pool).await.unwrap();
    call(&app, test::TestRequest::post().uri(url).set_json(json!({"storageIds": corners})), &user, StatusCode::FORBIDDEN).await;

    // Without aisles (Fresno's migrated floor map) the walk is straight lines.
    let fresno: Vec<i64> = sqlx::query_scalar("SELECT id FROM storage_space WHERE warehouse_id = 1 AND active AND map_x IS NOT NULL LIMIT 3").fetch_all(&state.pool).await.unwrap();
    assert_eq!(fresno.len(), 3);
    let straight = call(&app, test::TestRequest::post().uri("/api/warehouses/1/layout/route").set_json(json!({"storageIds": fresno})), &admin, StatusCode::OK).await;
    assert_eq!(straight["usesAisles"], false);
    assert!(straight["stops"].as_array().unwrap().iter().all(|s| s["x"].is_i64()), "placed from the old floor map");
    assert!(straight["length"].as_i64().unwrap() <= straight["walkOrderLength"].as_i64().unwrap());
}
