//! Login events (`auth_events`), lockout after repeated failures and a per-device limit
//! on failed badge-PIN attempts (T21).
//!
//! Settings (global, warehouse 0), with defaults:
//! - `max_failed_login_attempts` (5): failures within `failed_login_window_min` that lock a user.
//! - `failed_login_window_min` (15).
//! - `login_lockout_min` (15): how long a locked user can't log in.
//! - `max_failed_pin_attempts_per_device` (10): failed badge logins from one device within
//!   `failed_login_window_min` before that device is refused.

use sqlx::{query, query_scalar};

use crate::common::{AppState, DbError};

pub const LOGIN: &str = "LOGIN";
pub const FAILED: &str = "FAILED";
pub const ACCOUNT_LOCKED: &str = "ACCOUNT_LOCKED";
pub const PASSWORD_CHANGE: &str = "PASSWORD_CHANGE";
pub const ACCOUNT_UNLOCKED: &str = "ACCOUNT_UNLOCKED";
pub const PASSWORD_RESET: &str = "PASSWORD_RESET";

fn setting(app_state: &AppState, name: &str, default: i64) -> i64 {
    app_state.get_setting_as_i64_or_default(0, name, default)
}

fn minutes_ago(minutes: i64) -> String {
    format!("-{minutes} minutes")
}

pub async fn record(
    app_state: &AppState,
    user_id: Option<i64>,
    kind: &str,
    mobile: bool,
    device_id: Option<&str>,
) -> Result<(), DbError> {
    query("INSERT INTO auth_events (user_id, type, mobile_sign_in, device_id, created_by, updated_by) VALUES (?, ?, ?, ?, 0, 0)")
        .bind(user_id)
        .bind(kind)
        .bind(mobile)
        .bind(device_id)
        .execute(&app_state.pool)
        .await?;
    Ok(())
}

/// Whether the user was locked out within the last `login_lockout_min` minutes, and no admin
/// has unlocked them since.
pub async fn is_locked_out(app_state: &AppState, user_id: i64) -> Result<bool, DbError> {
    let lockout = setting(app_state, "login_lockout_min", 15);
    Ok(query_scalar(
        "SELECT EXISTS(SELECT 1 FROM auth_events WHERE user_id = ? AND type = ? AND datetime(created_at) > datetime('now', ?)
            AND id > COALESCE((SELECT MAX(id) FROM auth_events WHERE user_id = ? AND type = ?), 0))",
    )
    .bind(user_id)
    .bind(ACCOUNT_LOCKED)
    .bind(minutes_ago(lockout))
    .bind(user_id)
    .bind(ACCOUNT_UNLOCKED)
    .fetch_one(&app_state.pool)
    .await?)
}

/// Records a failed login. If it is the user's `max_failed_login_attempts`-th failure within
/// the window since their last successful login, lockout or unlock, locks the user out.
pub async fn record_failure(
    app_state: &AppState,
    user_id: Option<i64>,
    mobile: bool,
    device_id: Option<&str>,
) -> Result<(), DbError> {
    record(app_state, user_id, FAILED, mobile, device_id).await?;
    let Some(user_id) = user_id else { return Ok(()) };

    let window = setting(app_state, "failed_login_window_min", 15);
    let max_failures = setting(app_state, "max_failed_login_attempts", 5);
    let failures: i64 = query_scalar(
        "SELECT COUNT(*) FROM auth_events
         WHERE user_id = ? AND type = ? AND datetime(created_at) > datetime('now', ?)
           AND id > COALESCE((SELECT MAX(id) FROM auth_events WHERE user_id = ? AND type IN (?, ?, ?)), 0)",
    )
    .bind(user_id)
    .bind(FAILED)
    .bind(minutes_ago(window))
    .bind(user_id)
    .bind(LOGIN)
    .bind(ACCOUNT_LOCKED)
    .bind(ACCOUNT_UNLOCKED)
    .fetch_one(&app_state.pool)
    .await?;

    if failures >= max_failures {
        log::warn!("User {user_id} locked out after {failures} failed logins");
        record(app_state, Some(user_id), ACCOUNT_LOCKED, mobile, device_id).await?;
    }
    Ok(())
}

/// Whether this device has made too many failed badge logins within the window.
pub async fn is_device_rate_limited(app_state: &AppState, device_id: &str) -> Result<bool, DbError> {
    let window = setting(app_state, "failed_login_window_min", 15);
    let max_failures = setting(app_state, "max_failed_pin_attempts_per_device", 10);
    let failures: i64 = query_scalar(
        "SELECT COUNT(*) FROM auth_events
         WHERE device_id = ? AND type = ? AND mobile_sign_in AND datetime(created_at) > datetime('now', ?)",
    )
    .bind(device_id)
    .bind(FAILED)
    .bind(minutes_ago(window))
    .fetch_one(&app_state.pool)
    .await?;
    Ok(failures >= max_failures)
}
