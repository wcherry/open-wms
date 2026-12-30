//! Notification endpoints (agent_docs/design.md §14.3). Everything here is about the caller's
//! own feed and subscriptions.

mod service;

use std::collections::HashMap;

use actix_web::{delete, get, post, put, web, Error, HttpResponse};

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::{AppState, FlowError};
use crate::dto::CreateResponseDto;

pub use service::{exception_raised, Notification, NotificationFeed, Subscription, SubscriptionDto};
pub use service::is_webhook_url;
pub use service::is_email;
pub(crate) use service::{send_email, send_email_with};
use service::*;

/// My notifications
#[utoipa::path(
    get,
    tag = "Notifications",
    path = "/api/notifications",
    params(("unreadOnly" = Option<bool>, Query, description = "Only unread entries")),
    responses((status = 200, body = NotificationFeed, description = "The latest 100 entries, newest first, and the unread count")),
)]
#[get("/notifications")]
pub async fn get_notifications(
    web::Query(query): web::Query<HashMap<String, String>>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let unread_only = query.get("unreadOnly").is_some_and(|v| v == "true" || v == "1");
    let feed = find_feed(user.user_id, unread_only, &app_state.pool).await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(feed))
}

/// Mark a notification read
#[utoipa::path(
    put,
    tag = "Notifications",
    path = "/api/notifications/{id}/read",
    params(("id" = i64, Path, description = "Id of the notification")),
    responses((status = 200, body = CreateResponseDto), (status = 404, description = "No such unread notification of yours")),
)]
#[put("/notifications/{id:[0-9]+}/read")]
pub async fn put_notification_read(path: web::Path<i64>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    if mark_read(user.user_id, Some(id), &app_state.pool).await.map_err(FlowError::from)? == 0 {
        return Err(FlowError::NotFound(format!("Unread notification {id}")).into());
    }
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Marked read".to_string() }))
}

/// Mark all my notifications read
#[utoipa::path(
    put,
    tag = "Notifications",
    path = "/api/notifications/read-all",
    responses((status = 200, body = CreateResponseDto, description = "`id` is how many were marked")),
)]
#[put("/notifications/read-all")]
pub async fn put_notifications_read_all(user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let changed = mark_read(user.user_id, None, &app_state.pool).await.map_err(FlowError::from)?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id: changed as i64, message: format!("Marked {changed} read") }))
}

/// My notification subscriptions
#[utoipa::path(
    get,
    tag = "Notifications",
    path = "/api/notifications/subscriptions",
    responses((status = 200, body = Vec<Subscription>)),
)]
#[get("/notifications/subscriptions")]
pub async fn get_subscriptions(user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    Ok(HttpResponse::Ok().json(find_subscriptions(user.user_id, &app_state.pool).await.map_err(FlowError::from)?))
}

/// Subscribe to exceptions
///
/// `channel` is IN_APP, EMAIL (target = an email address) or WEBHOOK (target = an http(s) URL;
/// admins only). `warehouseId` 0 means every warehouse; `maxLevel` 0 means errors only, 1 adds
/// warnings.
#[utoipa::path(
    post,
    tag = "Notifications",
    path = "/api/notifications/subscriptions",
    request_body = SubscriptionDto,
    responses(
        (status = 200, body = CreateResponseDto, description = "The subscription was added"),
        (status = 400, description = "Bad channel, target, level or warehouse"),
        (status = 409, description = "The same subscription exists"),
    ),
)]
#[post("/notifications/subscriptions")]
pub async fn post_subscription(
    web::Json(body): web::Json<SubscriptionDto>,
    user: AuthenticatedUser,
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> {
    let id = add_subscription(&body, &user, &app_state.pool, app_state.config.allow_private_webhooks).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Subscribed".to_string() }))
}

/// Remove a subscription
#[utoipa::path(
    delete,
    tag = "Notifications",
    path = "/api/notifications/subscriptions/{id}",
    params(("id" = i64, Path, description = "Id of the subscription")),
    responses((status = 200, body = CreateResponseDto), (status = 404, description = "No such subscription of yours")),
)]
#[delete("/notifications/subscriptions/{id}")]
pub async fn delete_subscription(path: web::Path<i64>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    remove_subscription(id, &user, &app_state.pool).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message: "Unsubscribed".to_string() }))
}

/// Send a test notification
#[utoipa::path(
    post,
    tag = "Notifications",
    path = "/api/notifications/subscriptions/{id}/test",
    params(("id" = i64, Path, description = "Id of the subscription")),
    responses(
        (status = 200, body = CreateResponseDto, description = "It was sent"),
        (status = 400, description = "Sending failed; the message says why"),
        (status = 404, description = "No such subscription of yours"),
    ),
)]
#[post("/notifications/subscriptions/{id}/test")]
pub async fn post_test_subscription(path: web::Path<i64>, user: AuthenticatedUser, app_state: web::Data<AppState>) -> Result<HttpResponse, Error> {
    let id = path.into_inner();
    let message = test_subscription(id, &user, &app_state).await?;
    Ok(HttpResponse::Ok().json(CreateResponseDto { id, message }))
}

pub fn configure(conf: &mut web::ServiceConfig) {
    conf.service(get_notifications)
        .service(put_notifications_read_all)
        .service(put_notification_read)
        .service(get_subscriptions)
        .service(post_subscription)
        .service(delete_subscription)
        .service(post_test_subscription);
}
