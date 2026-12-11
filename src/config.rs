/// The configuration, read from the environment. Add additional settings as required.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub polling_interval: i64,
    pub jwt_secret: String,
    /// How long a login token is valid, in minutes (`JWT_EXPIRED_IN`, e.g. `12h`, `720m`, `720`).
    pub jwt_expires_in_min: i64,
    /// Max-age of the login cookie, in minutes (`JWT_MAXAGE`).
    pub jwt_maxage_min: i64,
    /// Browser origins allowed to call the API cross-origin (`ALLOWED_ORIGINS`, comma-separated).
    /// The app's own origin is always allowed.
    pub allowed_origins: Vec<String>,
    /// Send the login cookie only over HTTPS (`COOKIE_SECURE`, default true). Set it to false
    /// for local development over plain HTTP.
    pub cookie_secure: bool,
    pub max_db_connections: u32,
    pub port: u16,
    pub client_path: String,
    /// Load the demo data in migrations/seed/ into an empty database (development only).
    pub seed_demo_data: bool,
}

/// Default token and cookie lifetime: a 12-hour shift.
pub const DEFAULT_LOGIN_LIFETIME_MIN: i64 = 12 * 60;

fn env_flag(name: &str, default: bool) -> bool {
    std::env::var(name)
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
        .unwrap_or(default)
}

/// Parses a duration such as `90`, `90m`, `12h` or `1d` into minutes.
pub fn parse_duration_min(value: &str) -> Option<i64> {
    let value = value.trim().to_ascii_lowercase();
    let (number, unit) = match value.char_indices().find(|(_, c)| !c.is_ascii_digit()) {
        Some((i, _)) => value.split_at(i),
        None => (value.as_str(), "m"),
    };
    let number: i64 = number.parse().ok()?;
    let factor = match unit.trim() {
        "m" | "min" => 1,
        "h" => 60,
        "d" => 24 * 60,
        _ => return None,
    };
    (number > 0).then_some(number * factor)
}

/// Splits `ALLOWED_ORIGINS` into origins, without trailing slashes.
pub fn parse_origins(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|o| o.trim().trim_end_matches('/').to_string())
        .filter(|o| !o.is_empty())
        .collect()
}

impl Config {
    pub fn init() -> Config {
        let duration = |name: &str| match std::env::var(name) {
            Ok(v) => parse_duration_min(&v)
                .unwrap_or_else(|| panic!("{name} must be a duration such as 720, 720m, 12h or 1d")),
            Err(_) => DEFAULT_LOGIN_LIFETIME_MIN,
        };
        Config {
            database_url: std::env::var("DATABASE_URL").expect("DATABASE_URL must be set"),
            jwt_secret: std::env::var("JWT_SECRET").expect("JWT_SECRET must be set"),
            jwt_expires_in_min: duration("JWT_EXPIRED_IN"),
            jwt_maxage_min: duration("JWT_MAXAGE"),
            allowed_origins: parse_origins(&std::env::var("ALLOWED_ORIGINS").unwrap_or_default()),
            cookie_secure: env_flag("COOKIE_SECURE", true),
            polling_interval: std::env::var("POLLING_INTERVAL").unwrap_or("60".to_string()).parse().unwrap(),
            max_db_connections: std::env::var("MAX_DB_CONNECTIONS").unwrap_or("200".to_string()).parse().unwrap(),
            port: std::env::var("PORT").unwrap_or("8080".to_string()).parse().unwrap(),
            client_path: std::env::var("CLIENT_PATH").unwrap_or("./client/frontend/build/".to_string()),
            seed_demo_data: env_flag("SEED_DEMO_DATA", false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_parse_to_minutes() {
        assert_eq!(parse_duration_min("720"), Some(720));
        assert_eq!(parse_duration_min("60m"), Some(60));
        assert_eq!(parse_duration_min("12h"), Some(720));
        assert_eq!(parse_duration_min("1d"), Some(1440));
        assert_eq!(parse_duration_min("12x"), None);
        assert_eq!(parse_duration_min("0"), None);
        assert_eq!(parse_duration_min(""), None);
    }

    #[test]
    fn origins_are_split_and_trimmed() {
        assert_eq!(parse_origins(" https://a.example/, http://localhost:5173 ,"), ["https://a.example", "http://localhost:5173"]);
        assert!(parse_origins("").is_empty());
    }
}
