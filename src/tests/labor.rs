//! Group F step F2: labor productivity (agent_docs/design.md §21.2).
//!
//! Demo data: jblack (2), tjones (3), fsmith (4) and snone (5) are workers in warehouse 1 with
//! the "user" role; yesterday each worked 08:00 to 16:00 and finished 12 tasks (9007), and
//! tjones spent 30 minutes in a meeting. admin manages.

use actix_web::body::MessageBody;
use actix_web::dev::{Service, ServiceResponse};
use actix_web::http::StatusCode;
use actix_web::test;
use chrono::{Duration, Utc};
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

async fn exec(state: &AppState, sql: &str) -> i64 {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string())).execute(&state.pool).await.unwrap().last_insert_rowid()
}

/// A finished task done by `user` in warehouse `wh`, with its events at the given offsets (in
/// seconds) from two hours ago.
async fn finished(state: &AppState, wh: i64, kind: &str, user: i64, extra: &str, events: &[(&str, i64)]) -> i64 {
    let end = events.last().map(|e| e.1).unwrap_or(0);
    let id = exec(
        state,
        &format!(
            "INSERT INTO work_tasks (warehouse_id, kind, status, assigned_to, finished_at, created_by, updated_by{})
             VALUES ({wh}, '{kind}', 'DONE', {user}, datetime('now', '-2 hours', '+{end} seconds'), 1, 1{})",
            extra.split(';').next().map(|c| if c.is_empty() { String::new() } else { format!(", {c}") }).unwrap(),
            extra.split(';').nth(1).map(|v| format!(", {v}")).unwrap_or_default(),
        ),
    )
    .await;
    for (event, at) in events {
        exec(state, &format!("INSERT INTO work_task_events (task_id, event, user_id, at) VALUES ({id}, '{event}', {user}, datetime('now', '-2 hours', '+{at} seconds'))")).await;
    }
    id
}

async fn settle(state: &AppState) {
    let mut conn = state.pool.acquire().await.unwrap();
    crate::labor::service::settle(&mut conn).await.unwrap();
}

async fn settled(state: &AppState, id: i64) -> (Option<f64>, Option<i64>, i64, i64) {
    sqlx::query_as("SELECT standard_seconds, actual_seconds, COALESCE(units, 0), COALESCE(lines, 0) FROM work_tasks WHERE id = ?")
        .bind(id)
        .fetch_one(&state.pool)
        .await
        .unwrap()
}

fn standard(kind: &str, wh: i64, base: f64, per_unit: f64, per_line: f64) -> test::TestRequest {
    test::TestRequest::put().uri("/api/labor/standards").set_json(json!({
        "warehouseId": wh, "kind": kind, "baseSeconds": base, "perUnitSeconds": per_unit, "perLineSeconds": per_line,
    }))
}

#[actix_web::test]
async fn finished_tasks_get_their_standard_and_actual_time_without_pauses() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    call(&app, standard("MOVE", 2, 60.0, 2.0, 0.0), &admin, StatusCode::OK).await;
    call(&app, standard("RECEIVE", 2, 30.0, 0.0, 20.0), &admin, StatusCode::OK).await;
    call(&app, standard("COUNT", 2, 20.0, 0.0, 10.0), &admin, StatusCode::OK).await;

    // A move of 5: worked 120 s, paused 180 s, worked 100 s more.
    let lot = scalar(&state, "SELECT id FROM lots WHERE active LIMIT 1").await;
    let mv = finished(&state, 2, "MOVE", 3, &format!("lot_id, qty;{lot}, 5"), &[("CLAIMED", 0), ("STARTED", 10), ("PAUSED", 130), ("RESUMED", 310), ("DONE", 410)]).await;
    // A pallet received: one line per lot on it
    let pallet = scalar(&state, "SELECT pallet_id FROM lots WHERE active AND pallet_id IS NOT NULL GROUP BY pallet_id HAVING COUNT(*) >= 1 LIMIT 1").await;
    let lots = scalar(&state, &format!("SELECT COUNT(*) FROM lots WHERE pallet_id = {pallet} AND active")).await;
    let recv = finished(&state, 2, "RECEIVE", 3, &format!("pallet_id;{pallet}"), &[("STARTED", 0), ("DONE", 90)]).await;
    // A count of two lines
    let count = exec(&state, "INSERT INTO cycle_counts (warehouse_id, storage_id, scheduled_for, status) VALUES (2, (SELECT MIN(id) FROM storage_space), date('now'), 'COUNTED')").await;
    exec(&state, &format!("INSERT INTO cycle_count_lines (cycle_count_id, lot_id, sku, expected_qty, counted_qty) VALUES ({count}, {lot}, 'X', 3, 3), ({count}, {lot}, 'X', 4, 4)")).await;
    let cnt = finished(&state, 2, "COUNT", 3, &format!("cycle_count_id;{count}"), &[("STARTED", 0), ("DONE", 45)]).await;
    // Done from the web, never started on a handheld: a standard, but no actual time
    let web = finished(&state, 2, "MOVE", 3, &format!("lot_id, qty;{lot}, 1"), &[("DONE", 5)]).await;
    settle(&state).await;

    assert_eq!(settled(&state, mv).await, (Some(70.0), Some(220), 5, 1));
    assert_eq!(settled(&state, recv).await.0, Some(30.0 + 20.0 * lots as f64));
    assert_eq!(settled(&state, recv).await.1, Some(90));
    assert_eq!(settled(&state, cnt).await, (Some(40.0), Some(45), 7, 2));
    assert_eq!(settled(&state, web).await, (Some(62.0), None, 1, 1));
    assert_eq!(scalar(&state, &format!("SELECT done_by FROM work_tasks WHERE id = {mv}")).await, 3);

    // On a handheld: start, pause, resume and confirm leave an actual time.
    let task = exec(&state, &format!("INSERT INTO work_tasks (warehouse_id, kind, status, lot_id, qty, created_by, updated_by) VALUES (1, 'MOVE', 'OPEN', {lot}, 1, 1, 1)")).await;
    let user = login_user(&app).await;
    for step in ["start", "pause", "start"] {
        call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{task}/{step}")), &user, StatusCode::OK).await;
    }
    exec(&state, &format!("UPDATE work_tasks SET status = 'DONE', finished_at = CURRENT_TIMESTAMP WHERE id = {task}")).await;
    exec(&state, &format!("INSERT INTO work_task_events (task_id, event, user_id) VALUES ({task}, 'DONE', 2)")).await;
    settle(&state).await;
    let (std, actual, _, _) = settled(&state, task).await;
    assert!(std.unwrap() > 0.0 && actual.is_some(), "{std:?} {actual:?}");
}

#[actix_web::test]
async fn historical_standards_engineered_overrides_and_the_past_keeps_its_standard() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    // Ten timed picks in warehouse 2, 10 s to 100 s
    for i in 1..=10 {
        exec(&state, &format!(
            "INSERT INTO work_tasks (warehouse_id, kind, status, finished_at, actual_seconds, standard_seconds, done_by, created_by, updated_by)
             VALUES (2, 'PICK', 'DONE', datetime('now', '-1 day'), {}, 1, 2, 1, 1)", i * 10)).await;
    }
    {
        let mut conn = state.pool.acquire().await.unwrap();
        let made = crate::labor::service::refresh_historical(&mut conn, |_| 30).await.unwrap();
        assert!(made >= 1);
        // Refreshed at most weekly
        assert_eq!(crate::labor::service::refresh_historical(&mut conn, |_| 30).await.unwrap(), 0);
    }
    let pick = |s: &Value| s["inUse"].as_array().unwrap().iter().find(|x| x["kind"] == "PICK").unwrap().clone();
    let standards = call(&app, test::TestRequest::get().uri("/api/labor/standards?warehouseId=2"), &admin, StatusCode::OK).await;
    assert_eq!((pick(&standards)["source"].as_str(), pick(&standards)["baseSeconds"].as_f64(), pick(&standards)["samples"].as_i64()), (Some("HISTORICAL"), Some(55.0), Some(10)));

    // Finished under the historical standard
    let before = finished(&state, 2, "PICK", 3, "", &[("STARTED", 0), ("DONE", 50)]).await;
    let set = call(&app, standard("PICK", 2, 40.0, 0.0, 0.0), &admin, StatusCode::OK).await;
    assert_eq!((pick(&set)["source"].as_str(), pick(&set)["baseSeconds"].as_f64()), (Some("ENGINEERED"), Some(40.0)));
    let after = finished(&state, 2, "PICK", 3, "", &[("STARTED", 0), ("DONE", 50)]).await;
    settle(&state).await;
    assert_eq!(settled(&state, before).await.0, Some(55.0));
    assert_eq!(settled(&state, after).await.0, Some(40.0));
    // Cleared, the historical one applies again; the old ones are kept.
    let cleared = call(&app, test::TestRequest::put().uri("/api/labor/standards").set_json(json!({ "warehouseId": 2, "kind": "PICK", "clear": true })), &admin, StatusCode::OK).await;
    assert_eq!(pick(&cleared)["source"], "HISTORICAL");
    assert!(cleared["history"].as_array().unwrap().iter().any(|s| s["source"] == "ENGINEERED" && !s["endedAt"].is_null()));

    // Bad input
    call(&app, standard("YARD", 2, 1.0, 0.0, 0.0), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, standard("PICK", 2, -1.0, 0.0, 0.0), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, standard("PICK", 99, 1.0, 0.0, 0.0), &admin, StatusCode::NOT_FOUND).await;
}

#[actix_web::test]
async fn daily_totals_reconcile_and_export() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let day = (Utc::now() - Duration::days(1)).date_naive();
    let uri = |group: &str| format!("/api/labor/performance?warehouseId=1&from={day}&to={day}&groupBy={group}");
    let report = call(&app, test::TestRequest::get().uri(&uri("worker")), &admin, StatusCode::OK).await;
    let rows = report["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 4, "{report}");
    for r in rows {
        let (clocked, direct, indirect, unaccounted) =
            (r["clockedSeconds"].as_i64().unwrap(), r["directSeconds"].as_i64().unwrap(), r["indirectSeconds"].as_i64().unwrap(), r["unaccountedSeconds"].as_i64().unwrap());
        assert_eq!(clocked, 8 * 3600, "{r}");
        assert_eq!(clocked, direct + indirect + unaccounted, "{r}");
        assert_eq!(r["tasks"], 12);
        assert!(r["performance"].as_f64().unwrap() > 0.0 && r["utilization"].as_f64().unwrap() > 0.0, "{r}");
    }
    let ted = rows.iter().find(|r| r["key"] == "3").unwrap();
    assert_eq!((ted["label"].as_str(), ted["indirectSeconds"].as_i64()), (Some("Ted Jones"), Some(1800)));
    // Jack is quicker than Sam against the same standards.
    let perf = |k: &str| rows.iter().find(|r| r["key"] == k).unwrap()["performance"].as_f64().unwrap();
    assert!(perf("2") > perf("5"), "{report}");
    assert_eq!(report["total"]["tasks"], 48);
    assert_eq!(report["total"]["clockedSeconds"], 4 * 8 * 3600);

    // By kind: no clocked time; by team: shift 1; by day: one row
    let by_kind = call(&app, test::TestRequest::get().uri(&uri("kind")), &admin, StatusCode::OK).await;
    assert_eq!(by_kind["rows"].as_array().unwrap().len(), 3);
    assert!(by_kind["rows"][0]["clockedSeconds"].is_null());
    let by_team = call(&app, test::TestRequest::get().uri(&uri("team")), &admin, StatusCode::OK).await;
    assert_eq!((by_team["rows"].as_array().unwrap().len(), by_team["rows"][0]["label"].as_str()), (1, Some("Shift 1")));
    let by_day = call(&app, test::TestRequest::get().uri(&uri("day")), &admin, StatusCode::OK).await;
    assert_eq!(by_day["rows"][0]["key"], day.to_string());
    call(&app, test::TestRequest::get().uri(&format!("/api/labor/performance?from={day}&to={day}&groupBy=shoe")), &admin, StatusCode::BAD_REQUEST).await;
    call(&app, test::TestRequest::get().uri(&format!("/api/labor/performance?from={day}&to=2020-01-01")), &admin, StatusCode::BAD_REQUEST).await;

    let csv = test::call_service(&app, test::TestRequest::get().uri(&format!("{}&format=csv", uri("worker"))).insert_header(bearer(&admin)).to_request()).await;
    assert_eq!(csv.status(), StatusCode::OK);
    let body = String::from_utf8(test::read_body(csv).await.to_vec()).unwrap();
    assert!(body.starts_with("Group,Tasks,Units"), "{body}");
    assert_eq!(body.lines().count(), 6, "{body}");
    assert!(body.contains("Ted Jones,12,"));
}

#[actix_web::test]
async fn a_worker_sees_only_their_own_numbers() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let user = login_user(&app).await;
    let day = (Utc::now() - Duration::days(1)).date_naive();
    let mine = call(&app, test::TestRequest::get().uri(&format!("/api/labor/performance?from={day}&to={day}")), &user, StatusCode::OK).await;
    let keys: Vec<&str> = mine["rows"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
    assert_eq!(keys, vec!["2"]);
    call(&app, test::TestRequest::get().uri("/api/labor/performance?userId=3"), &user, StatusCode::FORBIDDEN).await;
    call(&app, test::TestRequest::get().uri("/api/labor/live?warehouseId=1"), &user, StatusCode::FORBIDDEN).await;
    call(&app, standard("PICK", 0, 10.0, 0.0, 0.0), &user, StatusCode::FORBIDDEN).await;
    // The standards themselves aren't secret.
    call(&app, test::TestRequest::get().uri("/api/labor/standards"), &user, StatusCode::OK).await;
    // A supervisor sees anyone's.
    let ted = call(&app, test::TestRequest::get().uri(&format!("/api/labor/performance?from={day}&to={day}&userId=3")), &admin, StatusCode::OK).await;
    assert_eq!(ted["rows"][0]["key"], "3");
}

#[actix_web::test]
async fn indirect_work_pauses_the_task_and_ends_when_a_task_starts() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;
    let tjones = login(&app, "tjones").await;
    let lot = scalar(&state, "SELECT id FROM lots WHERE active LIMIT 1").await;
    let task = exec(&state, &format!("INSERT INTO work_tasks (warehouse_id, kind, status, lot_id, qty, created_by, updated_by) VALUES (1, 'MOVE', 'OPEN', {lot}, 1, 1, 1)")).await;
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{task}/start")), &user, StatusCode::OK).await;

    let meeting = call(&app, test::TestRequest::post().uri("/api/labor/indirect").set_json(json!({ "activity": "meeting", "note": "Huddle" })), &user, StatusCode::CREATED).await;
    assert_eq!((meeting["activity"].as_str(), meeting["warehouseId"].as_i64()), (Some("MEETING"), Some(1)));
    assert_eq!(scalar(&state, &format!("SELECT status = 'ASSIGNED' FROM work_tasks WHERE id = {task}")).await, 1, "the task is paused");
    let day = call(&app, test::TestRequest::get().uri("/api/labor/me"), &user, StatusCode::OK).await;
    assert_eq!(day["activity"]["id"], meeting["id"]);

    // Someone else can't end it; a second activity ends the first.
    let id = meeting["id"].as_i64().unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/labor/indirect/{id}/end")), &tjones, StatusCode::NOT_FOUND).await;
    let cleaning = call(&app, test::TestRequest::post().uri("/api/labor/indirect").set_json(json!({ "activity": "CLEANING" })), &user, StatusCode::CREATED).await;
    assert_eq!(scalar(&state, &format!("SELECT ended_at IS NOT NULL FROM indirect_activities WHERE id = {id}")).await, 1);
    // Starting the task ends the activity.
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{task}/start")), &user, StatusCode::OK).await;
    let done = cleaning["id"].as_i64().unwrap();
    assert_eq!(scalar(&state, &format!("SELECT ended_at IS NOT NULL FROM indirect_activities WHERE id = {done}")).await, 1);
    call(&app, test::TestRequest::put().uri(&format!("/api/labor/indirect/{done}/end")), &user, StatusCode::CONFLICT).await;
    call(&app, test::TestRequest::post().uri("/api/labor/indirect").set_json(json!({ "activity": "NAPPING" })), &user, StatusCode::BAD_REQUEST).await;

    // A refused scan is counted against the task's worker.
    let other = scalar(&state, "SELECT scan_code IS NOT NULL FROM storage_space LIMIT 1").await;
    assert_eq!(other, 1);
    exec(&state, &format!("UPDATE work_tasks SET to_storage_id = (SELECT MIN(id) FROM storage_space WHERE warehouse_id = 1) WHERE id = {task}")).await;
    let wrong: String = sqlx::query_scalar("SELECT scan_code FROM storage_space WHERE warehouse_id = 1 AND scan_code IS NOT NULL ORDER BY id DESC LIMIT 1").fetch_one(&state.pool).await.unwrap();
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{task}/confirm")).set_json(json!({ "toStorageScanCode": wrong })), &user, StatusCode::BAD_REQUEST).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_task_events WHERE task_id = {task} AND event = 'REFUSED' AND user_id = 2")).await, 1);
    // A missing scan isn't a refused one.
    call(&app, test::TestRequest::put().uri(&format!("/api/tasks/{task}/confirm")).set_json(json!({})), &user, StatusCode::BAD_REQUEST).await;
    assert_eq!(scalar(&state, &format!("SELECT COUNT(*) FROM work_task_events WHERE task_id = {task} AND event = 'REFUSED'")).await, 1);
    let mine = call(&app, test::TestRequest::get().uri("/api/labor/performance"), &user, StatusCode::OK).await;
    assert_eq!(mine["total"]["refusedScans"], 1);
}

#[actix_web::test]
async fn an_idle_worker_is_raised_but_not_on_a_break_and_closes_when_busy() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;
    let tjones = login(&app, "tjones").await;
    // Clocked in 40 minutes ago: Ted (3), Fred (4, on a break) and Sam (5); Jack (2) 5 minutes ago.
    for user in [3, 4, 5] {
        exec(&state, &format!("INSERT INTO timeclock (user_id, clock_in) VALUES ({user}, datetime('now', '-40 minutes'))")).await;
    }
    exec(&state, "INSERT INTO timeclock (user_id, clock_in) VALUES (2, datetime('now', '-5 minutes'))").await;
    exec(&state, "INSERT INTO indirect_activities (user_id, warehouse_id, activity, started_at) VALUES (4, 1, 'BREAK', datetime('now', '-20 minutes'))").await;
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    let idle = |u: i64| format!("SELECT COUNT(*) FROM exceptions WHERE code = 32 AND ref_id = {u} AND status = 'NEW'");
    assert_eq!([scalar(&state, &idle(2)).await, scalar(&state, &idle(3)).await, scalar(&state, &idle(4)).await, scalar(&state, &idle(5)).await], [0, 1, 0, 1]);
    // Once per idle spell
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM exceptions WHERE code = 32").await, 2);

    let live = call(&app, test::TestRequest::get().uri("/api/labor/live?warehouseId=1"), &admin, StatusCode::OK).await;
    let ted = live.as_array().unwrap().iter().find(|w| w["userId"] == 3).expect("Ted is on the live view").clone();
    assert!(ted["idleMinutes"].as_i64().unwrap() >= 39, "{ted}");
    let fred = live.as_array().unwrap().iter().find(|w| w["userId"] == 4).unwrap().clone();
    assert_eq!((fred["activity"]["activity"].as_str(), fred["idleMinutes"].is_null()), (Some("BREAK"), true));
    let dashboard = call(&app, test::TestRequest::get().uri("/api/dashboard?warehouseId=1"), &admin, StatusCode::OK).await;
    assert!(dashboard["workers"]["idle"].as_i64().unwrap() >= 2 && dashboard["workers"]["busy"].as_i64().unwrap() >= 1, "{}", dashboard["workers"]);

    // Ted starts some indirect work: his exception closes.
    call(&app, test::TestRequest::post().uri("/api/labor/indirect").set_json(json!({ "activity": "CLEANING" })), &tjones, StatusCode::CREATED).await;
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM exceptions WHERE code = 32 AND ref_id = 3 AND status = 'RESOLVED'").await, 1);

    // Sam's idle time is recorded as training.
    let ex = scalar(&state, "SELECT id FROM exceptions WHERE code = 32 AND ref_id = 5 AND status = 'NEW'").await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    assert!(actions.as_array().unwrap().iter().any(|a| a["actionId"] == 320 && a["refId"] == 5), "{actions}");
    let training = actions.as_array().unwrap().iter().find(|a| a["actionId"] == 321 && a["refId"] == 1).expect("record as training").clone();
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(training), &admin, StatusCode::OK).await;
    let (activity, minutes): (String, i64) = sqlx::query_as(
        "SELECT activity, CAST((julianday(ended_at) - julianday(started_at)) * 1440 AS INTEGER) FROM indirect_activities WHERE user_id = 5 ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&state.pool)
    .await
    .unwrap();
    assert_eq!(activity, "TRAINING");
    assert!(minutes >= 39, "{minutes}");

    // Fred's break ends and he goes idle; he is given the next task.
    exec(&state, "UPDATE indirect_activities SET ended_at = datetime('now', '-30 minutes') WHERE user_id = 4 AND activity = 'BREAK'").await;
    exec(&state, "UPDATE timeclock SET clock_in = datetime('now', '-3 hours') WHERE user_id = 4").await;
    let lot = scalar(&state, "SELECT id FROM lots WHERE active LIMIT 1").await;
    exec(&state, "UPDATE work_tasks SET status = 'DONE' WHERE status IN ('OPEN', 'ASSIGNED', 'IN_PROGRESS')").await;
    let task = exec(&state, &format!("INSERT INTO work_tasks (warehouse_id, kind, status, lot_id, qty, created_by, updated_by) VALUES (1, 'MOVE', 'OPEN', {lot}, 1, 1, 1)")).await;
    crate::rules::operations_rules::operations_rules(&state).await.unwrap();
    let ex = scalar(&state, "SELECT id FROM exceptions WHERE code = 32 AND ref_id = 4 AND status = 'NEW'").await;
    let actions = call(&app, test::TestRequest::get().uri(&format!("/api/exceptions/{ex}/actions")), &admin, StatusCode::OK).await;
    let give = actions.as_array().unwrap().iter().find(|a| a["actionId"] == 320).unwrap().clone();
    call(&app, test::TestRequest::put().uri(&format!("/api/exceptions/{ex}")).set_json(give), &admin, StatusCode::OK).await;
    assert!(task > 0);
    assert_eq!(scalar(&state, "SELECT COUNT(*) FROM work_tasks WHERE assigned_to = 4 AND status = 'ASSIGNED' AND active").await, 1);
}
