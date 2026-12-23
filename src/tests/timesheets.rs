//! Web timesheets (T11): `GET /api/workers/timeclocks`.

use actix_web::http::StatusCode;
use actix_web::test;

use super::harness::*;

#[actix_web::test]
async fn timesheets_total_the_seeded_punches_with_overtime() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    // The seeded punches are in the week of Monday 5 February 2024, for users 3 and 5.
    let req = test::TestRequest::get()
        .uri("/api/workers/timeclocks?startWeek=2024-02-05")
        .insert_header(bearer(&admin))
        .to_request();
    let sheets = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;
    let sheets = sheets.as_array().expect("array");

    let names: Vec<&str> = sheets.iter().map(|s| s["username"].as_str().unwrap()).collect();
    assert_eq!(names, ["snone", "tjones"]);

    // snone works 8 hours every day; tjones works 10, 8, 9, 8 and 8 hours.
    let (snone, tjones) = (&sheets[0], &sheets[1]);
    assert_eq!((snone["normalTimeWorked"].as_i64(), snone["overtimeWorked"].as_i64()), (Some(2400), Some(0)));
    assert_eq!((tjones["normalTimeWorked"].as_i64(), tjones["overtimeWorked"].as_i64()), (Some(2400), Some(180)));
    assert_eq!(tjones["totalTimeHours"].as_f64(), Some(43.0));

    let monday = &tjones["days"][0];
    assert_eq!(monday["date"], "2024-02-05");
    assert_eq!(monday["punchTimes"].as_array().map(Vec::len), Some(2));
    assert_eq!(monday["punchTimes"][1]["timeWorked"], 360);
}

#[actix_web::test]
async fn timesheets_are_empty_for_a_week_without_punches() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let admin = login_admin(&app).await;

    let req = test::TestRequest::get()
        .uri("/api/workers/timeclocks?startWeek=2024-03-04")
        .insert_header(bearer(&admin))
        .to_request();
    let sheets = expect_status(test::call_service(&app, req).await, StatusCode::OK).await;

    assert_eq!(sheets.as_array().map(Vec::len), Some(0));
}

#[actix_web::test]
async fn timesheets_need_the_workforce_permission() {
    let state = test_state().await;
    let app = test_app(&state).await;
    let user = login_user(&app).await;

    let req = test::TestRequest::get().uri("/api/workers/timeclocks?startWeek=2024-02-05").insert_header(bearer(&user)).to_request();
    assert_eq!(test::call_service(&app, req).await.status(), StatusCode::FORBIDDEN);
}
