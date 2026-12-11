use std::collections::HashMap;
use std::hash::Hash;
use std::cmp::Eq;


use crate::{config::Config, model::Setting, auth::jwt_auth::AuthenticatedUser};
use actix_web::{HttpResponse, ResponseError, error::ErrorForbidden};
use chrono::NaiveDate;
use derive_more::Display;
use sqlx::{Sqlite, Pool};
use log::info;


/// Useful types for dealing with database pooled connections and errors
pub type DbPool = Pool<Sqlite>;
pub type DbError = sqlx::error::BoxDynError;
pub type IdResult = Result<i64, DbError>;

pub const ADMIN_ROLE: &str = "admin";

/// The Application state that is injected into every API service handlers
/// parameters. Add addtional state here as required.
#[derive(Clone)]
pub struct AppState {
    pub pool: DbPool,
    pub config: Config,
    pub settings: HashMap<i64, HashMap<String, String>>,
}

impl AppState {
    pub fn get_setting_as_string_or_default(&self, warehouse_id: i64, key: &str, default: &str) -> String {
        let value = self.settings.get(&warehouse_id).and_then(|it| it.get(key));
        match value {
            Some(v) => v.clone(),
            None => match self.settings.get(&0).and_then(|it| it.get(key)) {
                Some(v) => v.clone(),
                None => default.to_string(),
            }
        }
    }

    pub fn get_setting_as_i64_or_default(&self, warehouse_id: i64, key: &str, default: i64) -> i64 {
        let value = self.settings.get(&warehouse_id).and_then(|it| it.get(key));
        let value = match value {
            Some(v) => v.clone(),
            None => match self.settings.get(&0).and_then(|it| it.get(key)) {
                Some(v) => v.clone(),
                None => default.to_string(),
            }
        };
        value.parse::<i64>().unwrap_or(default)
    }
}

/// The supported error types, each supported error is formatted and then
/// converted into JSON.
#[derive(Debug, Display)]
pub enum ServiceError {
    #[display(r#"{{"error":"Internal Server Error - {}"}}"#, _0)]
    InternalServerError(String),

    #[display(r#"{{"error":"{}"}}"#, _0)]
    BadRequest(String),

    #[display(r#"{{"error":"Unauthorized"}}"#)]
    _Unauthorized,

    #[display(r#"{{"error":"{} not Found"}}"#, _0)]
    NotFound(String),
}

// Format the response as JSON instead of the default text
// actix_web::error::ErrorBadRequest(err)
// ref: https://stackoverflow.com/questions/64291039/how-to-return-the-error-description-in-a-invalid-json-request-body-to-the-client
// also see the following url for solution for all errors:
// ref: https://stackoverflow.com/questions/57878917/why-does-an-actix-web-service-send-text-plain-instead-of-json-for-an-auth-error
// actix_web::error::InternalError::from_response(
//     "",
//     HttpResponse::BadRequest()
//         .content_type("application/json")
//         .body(format!(r#"{{"error":"{}"}}"#, err)),
// )
impl ResponseError for ServiceError {
    fn error_response(&self) -> HttpResponse {
        log::error!("Error reported: {}", self);
        match *self {
            ServiceError::InternalServerError(ref _message) => HttpResponse::InternalServerError()
                .content_type("application/json")
                .body(self.to_string()),
            ServiceError::BadRequest(ref _message) => HttpResponse::BadRequest()
                .content_type("application/json")
                .body(self.to_string()),
            ServiceError::_Unauthorized => HttpResponse::Unauthorized()
                .content_type("application/json")
                .body(self.to_string()),
            ServiceError::NotFound(ref _message) => HttpResponse::NotFound()
                .content_type("application/json")
                .body(self.to_string()),
        }
    }
}

pub async fn load_settings(pool: &DbPool) -> Result<HashMap<i64, HashMap<String, String>>, DbError> {
    let settings = sqlx::query_as::<_, Setting>("SELECT * FROM settings")
        .fetch_all(pool)
        .await?;
    let mut global: HashMap<i64, HashMap<String, String>> = HashMap::new();
    settings
        .into_iter()
        .for_each(|it| {
            let warehouse_id = it.warehouse_id; 
            let map: &mut HashMap<String, String> = global.entry(warehouse_id).or_insert(HashMap::<String, String>::new());
            map.insert(it.name, it.value);
    });
    Ok(global)
}

pub fn start_of_this_week() -> NaiveDate {
    let now = chrono::Utc::now();
    let week = chrono::Datelike::iso_week(&now);
    NaiveDate::from_isoywd_opt(week.year(), week.week(), chrono::Weekday::Mon).expect("Invaid Date")
}

pub fn end_of_this_week() -> NaiveDate {
    let now = chrono::Utc::now();
    let week = chrono::Datelike::iso_week(&now);
    NaiveDate::from_isoywd_opt(week.year(), week.week(), chrono::Weekday::Sun).expect("Invaid Date")
}

pub fn get_date_from_map_or_default(map: &HashMap<String, String>, key: &str, default: NaiveDate) -> NaiveDate {
    let date = map.get(key);
    match date {
        Some(date) => NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap_or(default),
        None => default
    }
}

/// Fails with 403 unless the user is an admin.
pub fn has_admin_role(user: &AuthenticatedUser) -> Result<(), actix_web::Error> {
    if user.role.eq(ADMIN_ROLE) {
        Ok(())
    } else {
        info!("User {} is not an admin", user.user_id);
        Err(ErrorForbidden("Only admins can access this resource"))
    }
}

/// Fails with 403 unless the user is an admin or has an active worker record (floor work
/// such as receiving and scanning pallets).
pub async fn has_admin_or_worker_role(user: &AuthenticatedUser, pool: &DbPool) -> Result<(), actix_web::Error> {
    if user.role.eq(ADMIN_ROLE) {
        return Ok(());
    }
    let is_worker: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workers WHERE user_id = ? AND active)")
        .bind(user.user_id)
        .fetch_one(pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()))?;
    if is_worker {
        Ok(())
    } else {
        info!("User {} is neither an admin nor a worker", user.user_id);
        Err(ErrorForbidden("Only admins and workers can access this resource"))
    }
}

// pub fn bucket<T, U>(items: Vec<T>, c: impl Fn(&T) -> U) -> Vec<Vec<U>> {
//     let mut vec: Vec<Vec<U>> = Vec::new();

//     for item in items {
//         let result = c(&item);
//         let mut inner_vec = vec.iter_mut().find(|v| v[0] == result);

//         if let Some(inner_vec) = inner_vec {
//             inner_vec.push(result);
//         } else {
//             vec.push(vec![result]);
//         }
//     }

//     vec
// }



pub fn bucket<T : Sized,U: Hash + Eq>(items: Vec<T> , c: impl Fn(&T) -> U ) -> Vec<Vec<T>> {
    let vec: Vec<Vec<T>> = bucket_map(items, c).into_iter().map(|(_, v)| v).collect();

    return vec; 
}

pub fn bucket_map<T : Sized,U: Hash + Eq>(items: Vec<T> , c: impl Fn(&T) -> U ) -> HashMap<U, Vec<T>> {
    let mut map: HashMap<U, Vec<T>> = HashMap::new();
    for item in items {
        let result = c(&item);
        let inner_vec = map.get_mut(&result);
        if let Some(inner_vec) = inner_vec {
            inner_vec.push(item);
        } else {
            map.insert(result, vec![item]);
        }
    }

    return map; 
}

/// Parses a shift setting such as `08:00` or `24:00` into minutes after midnight.
fn shift_time_min(value: &str) -> Option<i64> {
    let (h, m) = value.trim().split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    ((0..=24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

pub type TimeWindow = (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>);

/// The default shift windows (settings `shift_N_start_time` / `shift_N_end_time`, N = 1..3)
/// for the day before, the day of and the day after `around`, sorted by start. `24:00` is
/// midnight at the end of the day, and a shift that ends at or before its start ends a day later.
pub fn default_shift_windows(app_state: &AppState, warehouse_id: i64, around: chrono::DateTime<chrono::Utc>) -> Vec<TimeWindow> {
    use chrono::{Duration, TimeZone, Utc};
    let defaults = [("08:00", "16:00"), ("16:00", "24:00"), ("24:00", "08:00")];
    let today = around.date_naive();
    let mut windows = Vec::new();
    for day_offset in -1..=1 {
        let day = Utc.from_utc_datetime(&(today + Duration::days(day_offset)).and_hms_opt(0, 0, 0).unwrap());
        for (n, (default_start, default_end)) in defaults.iter().enumerate() {
            let setting = |name: String, default: &str| {
                let value = app_state.get_setting_as_string_or_default(warehouse_id, &name, default);
                shift_time_min(&value).or_else(|| shift_time_min(default)).unwrap()
            };
            let start = setting(format!("shift_{}_start_time", n + 1), default_start);
            let mut end = setting(format!("shift_{}_end_time", n + 1), default_end);
            if end <= start {
                end += 24 * 60;
            }
            windows.push((day + Duration::minutes(start), day + Duration::minutes(end)));
        }
    }
    windows.sort();
    windows
}

/// The default shift containing `now`, and the one before it.
pub fn current_and_prior_shift(app_state: &AppState, warehouse_id: i64, now: chrono::DateTime<chrono::Utc>) -> Option<(TimeWindow, TimeWindow)> {
    let windows = default_shift_windows(app_state, warehouse_id, now);
    let current = *windows.iter().find(|(start, end)| *start <= now && now < *end)?;
    let prior = *windows.iter().filter(|(_, end)| *end <= current.0).max_by_key(|(_, end)| *end)?;
    Some((current, prior))
}
