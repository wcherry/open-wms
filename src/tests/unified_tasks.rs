//! Group F step F1: unified task management (agent_docs/design.md §21.1).
//!
//! Demo data: DEMO-RECV-1 (warehouse 1) is a SCHEDULED receiving load with pallets DEMO-R-0001
//! to 0003. jblack (user 2) and tjones (user 3) are workers with the "user" role; admin manages.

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

async fn scalar(state: &AppState, sql: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

async fn text(state: &AppState, sql: &str) -> String {
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&state.pool).await.unwrap()
}

async fn exec(state: &AppState, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap();
}

/// The task of a kind for a pallet: (id, status).
async fn pallet_task(state: &AppState, kind: &str, pallet: i64) -> Option<(i64, String)> {
    sqlx::query_as("SELECT id, status FROM work_tasks WHERE kind = ? AND pallet_id = ? AND active ORDER BY id DESC LIMIT 1")
        .bind(kind)
        .bind(pallet)
        .fetch_optional(&state.pool)
        .await
        .unwrap()
}

/// An open task made by hand (moves are; the queue doesn't care how), in warehouse 1.
async fn open_task(state: &AppState, kind: &str, priority: i64, due: Option<&str>, from: Option<i64>) -> i64 {
    sqlx::query(
        "INSERT INTO work_tasks (warehouse_id, kind, status, priority, due_at, from_storage_id, zone, qty, created_by, updated_by)
         VALUES (1, ?, 'OPEN', ?, ?, ?, (SELECT storage_region FROM storage_space WHERE id = ?), 1, 1, 1)",
    )
    .bind(kind)
    .bind(priority)
    .bind(due)
    .bind(from)
    .bind(from)
    .execute(&state.pool)
    .await
    .unwrap()
    .last_insert_rowid()
}

/// Every live move and replenish task out of the way, so a test starts from an empty queue.
async fn clear_moves(state: &AppState) {
    exec(state, "UPDATE work_tasks SET status = 'DONE' WHERE kind IN ('MOVE', 'REPLENISH') AND status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')").await;
}

fn next(kinds: &str) -> test::TestRequest {
    test::TestRequest::get().uri(&format!("/api/mobile/tasks/next?warehouseId=1&kinds={kinds}"))
}

async fn next_id<S, B>(app: &S, kinds: &str, token: &str) -> Option<i64>
where
    S: Service<actix_http::Request, Response = ServiceResponse<B>, Error = actix_web::Error>,
    B: MessageBody,
{
    let resp = test::call_service(app, next(kinds).insert_header(bearer(token)).to_request()).await;
    if resp.status() == StatusCode::NO_CONTENT {
        return None;
    }
    Some(expect_status(resp, StatusCode::OK).await["taskId"].as_i64().unwrap())
}

#[actix_web::test]
async fn each_cause_makes_and_closes_its_task() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let load = scalar(&state, "SELECT id FROM loads WHERE reference_number = 'DEMO-RECV-1'").await;
    let pallet = scalar(&state, "SELECT id FROM pallets WHERE scan_code = 'DEMO-R-0001'").await;

    // A scheduled load isn't work yet.
    assert_eq!(pallet_task(&state, "RECEIVE", pallet).await, None);
    // At the dock, each pallet is a RECEIVE task, made with the status change.
    let status = |s: &str| test::TestRequest::put().uri(&format!("/api/loads/{load}/status")).set_json(json!({ "status": s }));
    call(&app, status("AT_DOCK"), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_tasks WHERE kind = 'RECEIVE' AND load_id = {load} AND status = 'OPEN'")).await, 3);

    // Receiving the pallet finishes its task and makes its PUTAWAY task.
    let (receive, _) = pallet_task(&state, "RECEIVE", pallet).await.unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/loads/{load}/receive/{pallet}")), &user, StatusCode::OK).await;
    assert_eq!(pallet_task(&state, "RECEIVE", pallet).await, Some((receive, "DONE".to_string())));
    let (putaway, open) = pallet_task(&state, "PUTAWAY", pallet).await.unwrap();
    assert_eq!(open, "OPEN");
    // Who received it, in the task's record
    assert_eq!(scalar(&state, &format!("SELECT user_id FROM work_task_events WHERE task_id = {receive} AND event = 'DONE'")).await, 2);

    // The board shows it with the suggested location; putting it away finishes it.
    let board = call(&app, test::TestRequest::get().uri("/api/tasks?warehouseId=1&kind=PUTAWAY"), &admin, StatusCode::OK).await;
    let listed = board.as_array().unwrap().iter().find(|t| t["id"] == putaway).expect("the putaway task is on the board").clone();
    assert_eq!((listed["title"].as_str(), listed["toLocation"].as_str()), (Some("Put away pallet DEMO-R-0001"), Some("Fresh Veggies")));
    let fresh = text(&state, "SELECT scan_code FROM storage_space WHERE warehouse_id = 1 AND name = 'Fresh Veggies'").await;
    call(&app, test::TestRequest::put().uri(&format!("/api/pallets/{pallet}/putaway")).set_json(json!({ "storageScanCode": fresh })), &user, StatusCode::OK).await;
    assert_eq!(pallet_task(&state, "PUTAWAY", pallet).await, Some((putaway, "DONE".to_string())));

    // Cancelling the load cancels the rest of its receiving.
    call(&app, status("CANCELLED"), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_tasks WHERE kind = 'RECEIVE' AND load_id = {load} AND status = 'CANCELLED'")).await, 2);

    // A scheduled count is a COUNT task; cancelling the count cancels it.
    let storage = scalar(&state, "SELECT id FROM storage_space WHERE warehouse_id = 1 AND active
        AND id NOT IN (SELECT storage_id FROM cycle_counts WHERE status = 'PENDING') ORDER BY id LIMIT 1").await;
    let scheduled = call(&app, test::TestRequest::post().uri("/api/cycle-counts").set_json(json!({ "warehouseId": 1, "storageIds": [storage] })), &admin, StatusCode::OK).await;
    let count = scheduled["created"][0].as_i64().unwrap();
    let task = |status: &str| format!("SELECT COUNT(*) FROM work_tasks WHERE kind = 'COUNT' AND cycle_count_id = {count} AND status = '{status}'");
    assert_eq!(scalar(&state, &task("OPEN")).await, 1);
    call(&app, test::TestRequest::delete().uri(&format!("/api/cycle-counts/{count}")), &admin, StatusCode::OK).await;
    assert_eq!(scalar(&state, &task("CANCELLED")).await, 1);

    // Submitting a count finishes its task (the demo data's pending count).
    let pending = scalar(&state, "SELECT id FROM cycle_counts WHERE status = 'PENDING' AND warehouse_id = 1 ORDER BY id LIMIT 1").await;
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/cycle-counts/{pending}")), &user, StatusCode::OK).await;
    let lines: Vec<Value> = detail["lines"].as_array().unwrap().iter().map(|l| json!({ "lotId": l["lotId"], "countedQty": l["expectedQty"] })).collect();
    call(&app, test::TestRequest::put().uri(&format!("/api/cycle-counts/{pending}")).set_json(json!({ "lines": lines })), &user, StatusCode::OK).await;
    let done: (String, Option<i64>) = sqlx::query_as("SELECT status, assigned_to FROM work_tasks WHERE kind = 'COUNT' AND cycle_count_id = ?").bind(pending).fetch_one(&state.pool).await.unwrap();
    assert_eq!(done, ("DONE".to_string(), Some(2)));
    // Receive, putaway and count tasks are finished by their own screens, not by confirm.
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{putaway}/confirm")).set_json(json!({})), &user, StatusCode::BAD_REQUEST).await;
}

#[actix_web::test]
async fn the_queue_goes_by_priority_then_lateness_then_kind_then_nearness() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    clear_moves(&state).await;

    // Priority first, then the late one, then the rest.
    let normal = open_task(&state, "MOVE", 3, None, None).await;
    let late = open_task(&state, "MOVE", 3, Some("2020-01-01 08:00:00"), None).await;
    let urgent = open_task(&state, "MOVE", 1, None, None).await;
    for expected in [urgent, late, normal] {
        let got = next_id(&app, "MOVE", &user).await;
        assert_eq!(got, Some(expected));
        exec(&state, &format!("UPDATE work_tasks SET status = 'DONE' WHERE id = {expected}")).await;
    }
    assert_eq!(next_id(&app, "MOVE", &user).await, None);

    // The role's kind order: a "user" gets replenishment before moves.
    let mv = open_task(&state, "MOVE", 3, None, None).await;
    let rp = open_task(&state, "REPLENISH", 3, None, None).await;
    assert_eq!(next_id(&app, "MOVE,REPLENISH", &user).await, Some(rp));
    // A worker's own list replaces the role's.
    exec(&state, &format!("UPDATE work_tasks SET status = 'OPEN', assigned_to = NULL WHERE id = {rp}")).await;
    let admin = login_admin(&app).await;
    call(&app, test::TestRequest::put().uri("/api/tasks/workers/2").set_json(json!({ "kinds": ["MOVE", "PICK"] })), &admin, StatusCode::NO_CONTENT).await;
    assert_eq!(next_id(&app, "MOVE,REPLENISH", &user).await, Some(mv));
    call(&app, test::TestRequest::put().uri("/api/tasks/workers/2").set_json(json!({ "kinds": ["LIFT"] })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::put().uri("/api/tasks/workers/2").set_json(json!({})), &admin, StatusCode::NO_CONTENT).await;
    clear_moves(&state).await;

    // Then near where the worker last finished: the same region first.
    let regions: Vec<(i64, String)> = sqlx::query_as(
        "SELECT MIN(id), storage_region FROM storage_space WHERE warehouse_id = 1 AND active AND storage_region IS NOT NULL GROUP BY storage_region ORDER BY storage_region LIMIT 2",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap();
    let [(here, _), (there, _)] = regions.as_slice() else { panic!("the demo data has two regions") };
    let finished = open_task(&state, "MOVE", 3, None, None).await;
    exec(&state, &format!("UPDATE work_tasks SET status = 'DONE', to_storage_id = {there}, assigned_to = 2 WHERE id = {finished}")).await;
    exec(&state, &format!("INSERT INTO work_task_events (task_id, event, user_id) VALUES ({finished}, 'DONE', 2)")).await;
    let _far = open_task(&state, "MOVE", 3, None, Some(*here)).await;
    let near = open_task(&state, "MOVE", 3, None, Some(*there)).await;
    assert_eq!(next_id(&app, "MOVE", &user).await, Some(near));

    // A worker kept to one region isn't given tasks elsewhere.
    exec(&state, &format!("UPDATE work_tasks SET status = 'OPEN', assigned_to = NULL WHERE id = {near}")).await;
    call(&app, test::TestRequest::put().uri("/api/tasks/workers/2").set_json(json!({ "zones": ["No such region"] })), &admin, StatusCode::NO_CONTENT).await;
    assert_eq!(next_id(&app, "MOVE", &user).await, None);
}

#[actix_web::test]
async fn choosing_a_zone_puts_back_a_task_the_queue_claimed_elsewhere() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let admin = login_admin(&app).await;
    clear_moves(&state).await;
    let regions: Vec<(i64, String)> = sqlx::query_as(
        "SELECT MIN(id), storage_region FROM storage_space WHERE warehouse_id = 1 AND active AND storage_region IS NOT NULL GROUP BY storage_region ORDER BY storage_region LIMIT 2",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap();
    let [(a, _), (b, zone_b)] = regions.as_slice() else { panic!("the demo data has two regions") };
    let in_a = open_task(&state, "MOVE", 1, None, Some(*a)).await;
    let in_b = open_task(&state, "MOVE", 3, None, Some(*b)).await;
    // Before choosing a zone the queue hands them the urgent one, in A
    assert_eq!(next_id(&app, "MOVE", &user).await, Some(in_a));
    // Choosing B puts it back, not started, and gives them B's (KI-118)
    let in_zone = |z: &str| test::TestRequest::get().uri(&format!("/api/mobile/tasks/next?warehouseId=1&kinds=MOVE&zone={}", z.replace(' ', "%20")));
    let got = call(&app, in_zone(zone_b), &user, StatusCode::OK).await;
    assert_eq!(got["taskId"].as_i64(), Some(in_b), "{got}");
    assert_eq!(text(&state, &format!("SELECT status FROM work_tasks WHERE id = {in_a}")).await, "OPEN");
    // A task a supervisor gives them stays theirs whatever the zone
    exec(&state, &format!("UPDATE work_tasks SET status = 'DONE' WHERE id = {in_b}")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{in_a}/assign")).set_json(json!({ "userId": 2 })), &admin, StatusCode::OK).await;
    assert_eq!(call(&app, in_zone(zone_b), &user, StatusCode::OK).await["taskId"].as_i64(), Some(in_a));
}

#[actix_web::test]
async fn held_and_skipped_tasks_are_passed_over() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let jack = login_user(&app).await;
    let ted = login(&app, "tjones").await;
    clear_moves(&state).await;
    let first = open_task(&state, "MOVE", 2, None, None).await;
    let second = open_task(&state, "MOVE", 3, None, None).await;

    // Jack skips the first: it goes back to the queue, and he gets the second.
    assert_eq!(next_id(&app, "MOVE", &jack).await, Some(first));
    let skipped = call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{first}/skip")), &jack, StatusCode::OK).await;
    assert_eq!((skipped["status"].as_str(), skipped["assignedTo"].as_i64()), (Some("OPEN"), None));
    assert_eq!(next_id(&app, "MOVE", &jack).await, Some(second));

    // Held, the second isn't handed out even to Jack, who has it; Ted still gets the skipped one.
    let held = call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/hold")), &admin, StatusCode::OK).await;
    assert_eq!(held["held"], true);
    assert_eq!(next_id(&app, "MOVE", &jack).await, None);
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/start")), &jack, StatusCode::CONFLICT).await;
    assert_eq!(next_id(&app, "MOVE", &ted).await, Some(first));
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/release")), &admin, StatusCode::OK).await;
    assert_eq!(next_id(&app, "MOVE", &jack).await, Some(second));

    // Start, pause and resume are recorded; only the holder can pause.
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/start")), &ted, StatusCode::CONFLICT).await;
    assert_eq!(call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/start")), &jack, StatusCode::OK).await["status"], "IN_PROGRESS");
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/pause")), &ted, StatusCode::CONFLICT).await;
    assert_eq!(call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/pause")), &jack, StatusCode::OK).await["status"], "ASSIGNED");
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/start")), &jack, StatusCode::OK).await;
    // An in-progress task can't be held.
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{second}/hold")), &admin, StatusCode::CONFLICT).await;
    let detail = call(&app, test::TestRequest::get().uri(&format!("/api/tasks/{second}")), &admin, StatusCode::OK).await;
    let events: Vec<&str> = detail["events"].as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap()).collect();
    assert_eq!(events, ["CREATED", "CLAIMED", "HELD", "RELEASED", "STARTED", "PAUSED", "RESUMED"]);
    assert_eq!(detail["move"]["id"], second);
}

#[actix_web::test]
async fn two_workers_asking_at_once_never_get_the_same_task() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let jack = login_user(&app).await;
    let ted = login(&app, "tjones").await;
    clear_moves(&state).await;
    let only = open_task(&state, "MOVE", 1, None, None).await;
    let (a, b) = tokio::join!(next_id(&app, "MOVE", &jack), next_id(&app, "MOVE", &ted));
    let mut got: Vec<Option<i64>> = vec![a, b];
    got.sort();
    assert_eq!(got, [None, Some(only)]);
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_task_events WHERE task_id = {only} AND event = 'CLAIMED'")).await, 1);
}

#[actix_web::test]
async fn supervisors_assign_reprioritize_and_hold_in_bulk() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    clear_moves(&state).await;
    let ids: Vec<i64> = vec![open_task(&state, "MOVE", 3, None, None).await, open_task(&state, "MOVE", 3, None, None).await];
    let bulk = |body: Value| test::TestRequest::put().uri("/api/tasks/bulk").set_json(body);

    call(&app, bulk(json!({ "ids": ids, "action": "ASSIGN", "userId": 3 })), &user, StatusCode::FORBIDDEN).await;
    let assigned = call(&app, bulk(json!({ "ids": ids, "action": "ASSIGN", "userId": 3 })), &admin, StatusCode::OK).await;
    assert!(assigned.as_array().unwrap().iter().all(|t| t["assignedTo"] == 3 && t["status"] == "ASSIGNED"), "{assigned}");
    call(&app, bulk(json!({ "ids": ids, "action": "PRIORITY", "priority": 1 })), &admin, StatusCode::OK).await;
    call(&app, bulk(json!({ "ids": ids, "action": "HOLD" })), &admin, StatusCode::OK).await;
    let listed = call(&app, test::TestRequest::get().uri("/api/tasks?warehouseId=1&kind=MOVE&assignedTo=3"), &admin, StatusCode::OK).await;
    assert!(listed.as_array().unwrap().iter().all(|t| t["priority"] == 1 && t["held"] == true), "{listed}");
    assert_eq!(listed.as_array().unwrap().len(), 2);

    // All or nothing: a finished task in the list changes none of them.
    let finished = open_task(&state, "MOVE", 3, None, None).await;
    exec(&state, &format!("UPDATE work_tasks SET status = 'DONE' WHERE id = {finished}")).await;
    call(&app, bulk(json!({ "ids": [ids[0], ids[1], finished], "action": "RELEASE" })), &admin, StatusCode::CONFLICT).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_tasks WHERE id IN ({}, {}) AND held", ids[0], ids[1])).await, 2);
    call(&app, bulk(json!({ "ids": ids, "action": "SHUFFLE" })), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, bulk(json!({ "ids": [], "action": "HOLD" })), &admin, StatusCode::BAD_REQUEST).await;

    // Back to the queue, and the record says what happened.
    call(&app, bulk(json!({ "ids": ids, "action": "ASSIGN", "userId": null })), &admin, StatusCode::OK).await;
    let events = scalar(&state, &format!("SELECT COUNT(*) FROM work_task_events WHERE task_id = {} AND event IN ('REASSIGNED', 'REPRIORITIZED', 'HELD')", ids[0])).await;
    assert_eq!(events, 4);
    let workers = call(&app, test::TestRequest::get().uri("/api/tasks/workers?warehouseId=1"), &admin, StatusCode::OK).await;
    assert!(workers.as_array().unwrap().iter().any(|w| w["id"] == 3 && w["kinds"][0] == "PICK"), "{workers}");
    // A pick follows its pick, and can't be cancelled here.
    let pick = sqlx::query_scalar::<_, i64>("SELECT id FROM work_tasks WHERE kind = 'PICK' LIMIT 1").fetch_optional(&state.pool).await.unwrap();
    if let Some(pick) = pick {
        let resp = test::call_service(&app, test::TestRequest::put().uri(&format!("/api/tasks/{pick}/cancel")).insert_header(bearer(&admin)).to_request()).await;
        assert!(resp.status() == StatusCode::BAD_REQUEST || resp.status() == StatusCode::CONFLICT);
    }
}

#[actix_web::test]
async fn a_stalled_task_is_raised_and_can_go_back_to_the_queue() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    clear_moves(&state).await;
    let task = open_task(&state, "MOVE", 3, None, None).await;
    exec(&state, &format!("UPDATE work_tasks SET status = 'IN_PROGRESS', assigned_to = 2, started_at = datetime('now', '-2 hours') WHERE id = {task}")).await;
    exec(&state, &format!("INSERT INTO work_task_events (task_id, event, user_id, at) VALUES ({task}, 'STARTED', 2, datetime('now', '-2 hours'))")).await;
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    let ex = scalar(&state, &format!("SELECT id FROM exceptions WHERE code = 31 AND ref_id = {task} AND status = 'NEW'")).await;

    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let back = actions.as_array().unwrap().iter().find(|a| a["actionId"] == 310).expect("return to the queue is offered").clone();
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(back), &admin, StatusCode::OK).await;
    let (status, holder): (String, Option<i64>) = sqlx::query_as("SELECT status, assigned_to FROM work_tasks WHERE id = ?").bind(task).fetch_one(&state.pool).await.unwrap();
    assert_eq!((status.as_str(), holder), ("OPEN", None));
}

#[actix_web::test]
async fn the_server_version_needs_no_sign_in() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let resp = test::call_service(&app, test::TestRequest::get().uri("/api/version").to_request()).await;
    let body = expect_status(resp, StatusCode::OK).await;
    assert_eq!(body["minMobileBuild"], crate::mobile::MIN_MOBILE_BUILD);
    assert!(!body["version"].as_str().unwrap().is_empty());
}

#[actix_web::test]
async fn a_task_paused_and_left_is_reported_stalled() {
    // KI-95: paused 45 minutes ago and still claimed; another paused 5 minutes ago; one resumed after its pause
    let state = test_state().await;
    let mut ids = Vec::new();
    for _ in 0..3 {
        ids.push(scalar(&state, "INSERT INTO work_tasks (warehouse_id, kind, status, assigned_to, priority, created_by, updated_by) VALUES (1, 'MOVE', 'ASSIGNED', 2, 3, 1, 1) RETURNING id").await);
    }
    for (id, ago) in [(ids[0], 45), (ids[1], 5), (ids[2], 50)] {
        exec(&state, &format!("INSERT INTO work_task_events (task_id, event, user_id, at) VALUES ({id}, 'PAUSED', 2, datetime('now', '-{ago} minutes'))")).await;
    }
    exec(&state, &format!("INSERT INTO work_task_events (task_id, event, user_id, at) VALUES ({}, 'REASSIGNED', 1, datetime('now', '-40 minutes'))", ids[2])).await;
    let mut conn = state.pool.acquire().await.unwrap();
    let stalled = crate::tasks::floor::stalled(&mut conn, |_| 30).await.unwrap();
    let ours: Vec<(i64, bool, i64)> = stalled.iter().filter(|s| ids.contains(&s.id)).map(|s| (s.id, s.paused, s.minutes)).collect();
    assert_eq!(ours, vec![(ids[0], true, 45)]);
}
