use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::hash::Hash;
use std::cmp::Eq;


use crate::{config::Config, model::Setting};
use actix_web::{HttpResponse, ResponseError};
use chrono::NaiveDate;
use derive_more::Display;
use sqlx::{Sqlite, Pool};
use log::info;


/// Useful types for dealing with database pooled connections and errors
pub type DbPool = Pool<Sqlite>;
pub type DbError = sqlx::error::BoxDynError;
pub type IdResult = Result<i64, DbError>;

pub type SettingsMap = HashMap<i64, HashMap<String, String>>;

/// The Application state that is injected into every API service handlers
/// parameters. Add addtional state here as required.
#[derive(Clone)]
pub struct AppState {
    pub pool: DbPool,
    pub config: Config,
    /// The `settings` table, cached by warehouse id (0 = global). Shared by every clone of the
    /// state, and replaced by [`AppState::reload_settings`].
    pub settings: Arc<RwLock<SettingsMap>>,
    /// The tenant this state (and its database) belongs to (design.md §15.4).
    pub tenant: String,
}

impl AppState {
    pub fn new(pool: DbPool, config: Config, settings: SettingsMap) -> Self {
        Self { pool, config, settings: Arc::new(RwLock::new(settings)), tenant: crate::tenancy::DEFAULT_TENANT.to_string() }
    }

    /// The same state for another tenant.
    pub fn for_tenant(mut self, tenant: &str) -> Self {
        self.tenant = tenant.to_string();
        self
    }

    /// Re-reads the settings from the database. Returns how many settings were loaded.
    pub async fn reload_settings(&self) -> Result<usize, DbError> {
        let settings = load_settings(&self.pool).await?;
        let count = settings.values().map(HashMap::len).sum();
        *self.settings.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = settings;
        Ok(count)
    }

    /// The warehouse's value for a setting, else the global one.
    fn setting(&self, warehouse_id: i64, key: &str) -> Option<String> {
        let settings = self.settings.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        settings
            .get(&warehouse_id)
            .and_then(|it| it.get(key))
            .or_else(|| settings.get(&0).and_then(|it| it.get(key)))
            .cloned()
    }

    pub fn get_setting_as_string_or_default(&self, warehouse_id: i64, key: &str, default: &str) -> String {
        self.setting(warehouse_id, key).unwrap_or_else(|| default.to_string())
    }

    pub fn get_setting_as_i64_or_default(&self, warehouse_id: i64, key: &str, default: i64) -> i64 {
        self.setting(warehouse_id, key).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(default)
    }
}

/// Every API error. Each is sent as `{"status", "message", "code"}`:
/// - `status` is `"fail"` for a problem with the request (4xx) and `"error"` for a server
///   problem (5xx);
/// - `message` is for people, JSON-escaped (it can quote request input);
/// - `code` is stable, for programs: `BAD_REQUEST`, `UNAUTHORIZED`, `FORBIDDEN`, `NOT_FOUND`,
///   `CONFLICT`, `TOO_MANY_REQUESTS`, `BAD_GATEWAY` (an outside service, such as the parcel
///   provider, failed or didn't answer) or `INTERNAL_ERROR`.
#[derive(Debug, Display)]
pub enum ServiceError {
    #[display("Internal Server Error - {}", _0)]
    InternalServerError(String),

    #[display("{}", _0)]
    BadRequest(String),

    #[display("{}", _0)]
    Unauthorized(String),

    #[display("{}", _0)]
    Forbidden(String),

    #[display("{} not found", _0)]
    NotFound(String),

    #[display("{}", _0)]
    Conflict(String),

    #[display("{}", _0)]
    TooManyRequests(String),

    #[display("{}", _0)]
    BadGateway(String),

    /// 503: a platform admin suspended the tenant (design.md §24.6)
    #[display("This organization is suspended")]
    Suspended,
}

impl ServiceError {
    pub fn code(&self) -> &'static str {
        match self {
            ServiceError::InternalServerError(_) => "INTERNAL_ERROR",
            ServiceError::BadRequest(_) => "BAD_REQUEST",
            ServiceError::Unauthorized(_) => "UNAUTHORIZED",
            ServiceError::Forbidden(_) => "FORBIDDEN",
            ServiceError::NotFound(_) => "NOT_FOUND",
            ServiceError::Conflict(_) => "CONFLICT",
            ServiceError::TooManyRequests(_) => "TOO_MANY_REQUESTS",
            ServiceError::BadGateway(_) => "BAD_GATEWAY",
            ServiceError::Suspended => "SUSPENDED",
        }
    }
}

impl ResponseError for ServiceError {
    fn status_code(&self) -> actix_web::http::StatusCode {
        use actix_web::http::StatusCode;
        match self {
            ServiceError::InternalServerError(_) => StatusCode::INTERNAL_SERVER_ERROR,
            ServiceError::BadRequest(_) => StatusCode::BAD_REQUEST,
            ServiceError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            ServiceError::Forbidden(_) => StatusCode::FORBIDDEN,
            ServiceError::NotFound(_) => StatusCode::NOT_FOUND,
            ServiceError::Conflict(_) => StatusCode::CONFLICT,
            ServiceError::TooManyRequests(_) => StatusCode::TOO_MANY_REQUESTS,
            ServiceError::BadGateway(_) => StatusCode::BAD_GATEWAY,
            ServiceError::Suspended => StatusCode::SERVICE_UNAVAILABLE,
        }
    }

    fn error_response(&self) -> HttpResponse {
        let status = self.status_code();
        if status.is_server_error() && !matches!(self, ServiceError::Suspended) {
            log::error!("Error reported: {}", self);
        } else {
            info!("Request failed ({}): {}", self.code(), self);
        }
        HttpResponse::build(status).json(serde_json::json!({
            "status": if status.is_server_error() { "error" } else { "fail" },
            "message": self.to_string(),
            "code": self.code(),
        }))
    }
}

/// Why a workflow request failed: something the client can fix, or a database error. Handlers
/// turn it into a [`ServiceError`] with `?`.
#[derive(Debug)]
pub enum FlowError {
    /// 404: the thing the request names doesn't exist.
    NotFound(String),
    /// 400: the request doesn't fit the current state, or its input is invalid.
    Invalid(String),
    /// 409: the request clashes with other data (a duplicate scan code, a dock in use).
    Conflict(String),
    /// 502: an outside service (the parcel provider) failed, refused or timed out.
    Upstream(String),
    Db(DbError),
}

pub type FlowResult<T> = Result<T, FlowError>;

impl From<sqlx::Error> for FlowError {
    fn from(err: sqlx::Error) -> Self {
        FlowError::Db(Box::new(err))
    }
}

impl From<DbError> for FlowError {
    fn from(err: DbError) -> Self {
        FlowError::Db(err)
    }
}

impl From<FlowError> for ServiceError {
    fn from(err: FlowError) -> Self {
        match err {
            FlowError::NotFound(what) => ServiceError::NotFound(what),
            FlowError::Invalid(message) => ServiceError::BadRequest(message),
            FlowError::Conflict(message) => ServiceError::Conflict(message),
            FlowError::Upstream(message) => ServiceError::BadGateway(message),
            FlowError::Db(err) => ServiceError::InternalServerError(err.to_string()),
        }
    }
}

impl From<FlowError> for actix_web::Error {
    fn from(err: FlowError) -> Self {
        ServiceError::from(err).into()
    }
}

/// `datetime` in the `YYYY-MM-DD HH:MM:SS` form SQLite's date functions compare correctly.
pub fn db_time(time: chrono::DateTime<chrono::Utc>) -> String {
    time.format("%Y-%m-%d %H:%M:%S").to_string()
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

/// The query parameter as a date (`YYYY-MM-DD`), or `default` if it's absent. A value that
/// isn't a date is a 400.
pub fn query_date(query: &HashMap<String, String>, key: &str, default: NaiveDate) -> Result<NaiveDate, ServiceError> {
    match query.get(key) {
        Some(value) => NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
            .map_err(|_| ServiceError::BadRequest(format!("{key} must be a date (YYYY-MM-DD): {value}"))),
        None => Ok(default),
    }
}

/// The query parameter as a whole number, or `default` if it's absent. Anything else is a 400.
pub fn query_i64(query: &HashMap<String, String>, key: &str, default: i64) -> Result<i64, ServiceError> {
    match query.get(key) {
        Some(value) => value
            .trim()
            .parse()
            .map_err(|_| ServiceError::BadRequest(format!("{key} must be a whole number: {value}"))),
        None => Ok(default),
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
pub(crate) fn shift_time_min(value: &str) -> Option<i64> {
    let (h, m) = value.trim().split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    ((0..=24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

pub type TimeWindow = (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>);

/// The warehouse's time zone: the `time_zone` setting, an IANA name such as
/// `America/Los_Angeles` (design.md §15.9). UTC if it is unset or unknown.
pub fn warehouse_tz(app_state: &AppState, warehouse_id: i64) -> chrono_tz::Tz {
    let name = app_state.get_setting_as_string_or_default(warehouse_id, "time_zone", "UTC");
    parse_time_zone(&name).unwrap_or_else(|| {
        log::warn!("Unknown time_zone {name:?} for warehouse {warehouse_id}; using UTC");
        chrono_tz::UTC
    })
}

/// An IANA time zone name, or one of the old US abbreviations (PST, EST, ...).
pub fn parse_time_zone(name: &str) -> Option<chrono_tz::Tz> {
    let name = match name.trim() {
        "PST" | "PDT" => "America/Los_Angeles",
        "MST" | "MDT" => "America/Denver",
        "CST" | "CDT" => "America/Chicago",
        "EST" | "EDT" => "America/New_York",
        other => other,
    };
    name.parse().ok()
}

/// A wall-clock time in a zone as UTC. In the hour a DST change skips, the time an hour later;
/// in the hour it repeats, the earlier one.
pub fn local_to_utc(tz: chrono_tz::Tz, local: chrono::NaiveDateTime) -> chrono::DateTime<chrono::Utc> {
    use chrono::TimeZone;
    tz.from_local_datetime(&local)
        .earliest()
        .or_else(|| tz.from_local_datetime(&(local + chrono::Duration::hours(1))).earliest())
        .map(|t| t.with_timezone(&chrono::Utc))
        .unwrap_or_else(|| chrono::Utc.from_utc_datetime(&local))
}

/// Today in the warehouse's time zone: the date, and its start and end as UTC times in the
/// database's format (KI-43).
pub fn local_today(app_state: &AppState, warehouse_id: i64, now: chrono::DateTime<chrono::Utc>) -> (chrono::NaiveDate, String, String) {
    let tz = warehouse_tz(app_state, warehouse_id);
    let today = now.with_timezone(&tz).date_naive();
    let midnight = today.and_hms_opt(0, 0, 0).unwrap();
    let start = local_to_utc(tz, midnight);
    let end = local_to_utc(tz, midnight + chrono::Duration::days(1));
    (today, db_time(start), db_time(end))
}

/// The default shift windows (settings `shift_N_start_time` / `shift_N_end_time`, N = 1..3)
/// for the day before, the day of and the day after `around`, sorted by start. Times are wall
/// clock in the warehouse's time zone. `24:00` is midnight at the end of the day, and a shift that
/// ends at or before its start ends a day later.
pub fn default_shift_windows(app_state: &AppState, warehouse_id: i64, around: chrono::DateTime<chrono::Utc>) -> Vec<TimeWindow> {
    use chrono::Duration;
    let tz = warehouse_tz(app_state, warehouse_id);
    let defaults = [("08:00", "16:00"), ("16:00", "24:00"), ("24:00", "08:00")];
    let today = around.with_timezone(&tz).date_naive();
    let mut windows = Vec::new();
    for day_offset in -1..=1 {
        let midnight = (today + Duration::days(day_offset)).and_hms_opt(0, 0, 0).unwrap();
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
            windows.push((local_to_utc(tz, midnight + Duration::minutes(start)), local_to_utc(tz, midnight + Duration::minutes(end))));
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
