/// The configuration, read from the environment. Add additional settings as required.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    /// Minutes between runs of the rules engine (`POLLING_INTERVAL_MIN`, e.g. `60` or `1h`).
    pub polling_interval_min: i64,
    pub jwt_secret: String,
    /// Browser origins allowed to call the API cross-origin (`ALLOWED_ORIGINS`, comma-separated).
    /// The app's own origin is always allowed.
    pub allowed_origins: Vec<String>,
    /// The web app's address for links in emails (`PUBLIC_URL`, e.g. `https://wms.example.com`);
    /// default the first of `allowed_origins`. See `web_url`.
    pub public_url: Option<String>,
    /// Send the login cookie only over HTTPS (`COOKIE_SECURE`, default true). Set it to false
    /// for local development over plain HTTP.
    pub cookie_secure: bool,
    pub max_db_connections: u32,
    pub port: u16,
    pub client_path: String,
    /// Load the demo data in migrations/seed/ into an empty database (development only).
    pub seed_demo_data: bool,
    /// Password given to the demo users when the demo data loads into an empty database
    /// (`DEMO_PASSWORD`; end-to-end tests and local checks, agent_docs/roadmaps/group-k-e2e-testing.md).
    pub demo_password: Option<String>,
    /// Password of an `admin` user created in a tenant database that has no users at startup
    /// (`INITIAL_ADMIN_PASSWORD`), so a new tenant can be signed into.
    pub initial_admin_password: Option<String>,
    /// SMTP server for email notifications (`SMTP_URL`, e.g. `smtps://user:pass@host:465`).
    /// Email subscriptions fail without it.
    pub smtp_url: Option<String>,
    /// The From address of notification emails (`SMTP_FROM`).
    pub smtp_from: String,
    /// More tenants, each with its own database (`TENANTS=code=url,...`; design.md §15.4).
    pub tenants: Vec<(String, String)>,
    /// OpenID Connect single sign-on, when `OIDC_ISSUER` is set (design.md §15.3).
    pub oidc: Option<OidcConfig>,
    /// Parcel shipping through EasyPost, when `PARCEL_API_KEY` is set (design.md §17.9).
    pub parcel: Option<ParcelConfig>,
    /// Let webhooks go to internal addresses (`ALLOW_PRIVATE_WEBHOOKS`, default false), for
    /// on-site integrations (design.md §24.2).
    pub allow_private_webhooks: bool,
    /// Where archived history and ledger rows go (`ARCHIVE_DIR`; default an `archive` folder next
    /// to the SQLite database file), one database per tenant and year (design.md §24.3).
    pub archive_dir: std::path::PathBuf,
    /// Mobile push through Firebase Cloud Messaging (design.md §24.5): set when `FCM_CREDENTIALS`
    /// names a service account file. Without it nothing is pushed.
    pub push: Option<crate::push::PushConfig>,
    /// The control database: tenants and platform admins (`CONTROL_DATABASE_URL`; default
    /// `control.db` beside the default tenant's database). design.md §24.6.
    pub control_database_url: String,
    /// Where a tenant created without a database URL gets its SQLite file (`TENANT_DATA_DIR`;
    /// default the default tenant's folder).
    pub tenant_data_dir: std::path::PathBuf,
    /// A tenant's idle connections close after this long (`TENANT_IDLE_MINUTES`, default 30).
    pub tenant_idle: std::time::Duration,
}

/// The folder of the default tenant's SQLite file, else `.`.
pub fn data_dir(database_url: &str) -> std::path::PathBuf {
    default_archive_dir(database_url).parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| std::path::PathBuf::from("."))
}

/// The default archive folder: beside the default tenant's SQLite file, else `./archive`.
pub fn default_archive_dir(database_url: &str) -> std::path::PathBuf {
    let path = database_url.strip_prefix("sqlite://").or_else(|| database_url.strip_prefix("sqlite:")).unwrap_or("");
    let path = path.split('?').next().unwrap_or("");
    match std::path::Path::new(path).parent() {
        Some(dir) if !path.is_empty() && !path.starts_with(':') => dir.join("archive"),
        _ => std::path::PathBuf::from("archive"),
    }
}

/// The parcel provider's account. The key stays in `.env`, never in git.
#[derive(Clone)]
pub struct ParcelConfig {
    /// EasyPost's API key (a test key while trying it out)
    pub api_key: String,
    /// The API's base URL (`PARCEL_API_URL`, default `https://api.easypost.com/v2`)
    pub api_url: String,
    /// The secret EasyPost signs tracking webhooks with (`PARCEL_WEBHOOK_SECRET`); without it
    /// the tracking webhook refuses every call.
    pub webhook_secret: Option<String>,
    /// How long a provider call may take (`PARCEL_TIMEOUT_SECS`, default 20)
    pub timeout: std::time::Duration,
}

impl std::fmt::Debug for ParcelConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParcelConfig").field("api_url", &self.api_url).finish_non_exhaustive()
    }
}

impl ParcelConfig {
    fn from_env() -> Option<ParcelConfig> {
        let var = |name: &str| std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        Some(ParcelConfig {
            api_key: var("PARCEL_API_KEY")?,
            api_url: var("PARCEL_API_URL").unwrap_or_else(|| "https://api.easypost.com/v2".to_string()).trim_end_matches('/').to_string(),
            webhook_secret: var("PARCEL_WEBHOOK_SECRET"),
            timeout: std::time::Duration::from_secs(
                var("PARCEL_TIMEOUT_SECS").map(|v| v.parse().expect("PARCEL_TIMEOUT_SECS must be a whole number of seconds")).unwrap_or(20),
            ),
        })
    }
}

/// Single sign-on settings.
#[derive(Debug, Clone)]
pub struct OidcConfig {
    /// The issuer URL; its `/.well-known/openid-configuration` is read at sign-in.
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    /// Where the provider sends the browser back: this server's `/api/sso/callback`.
    pub redirect_url: String,
    /// The button label on the login page, e.g. "Sign in with Okta".
    pub label: String,
    /// Create a `user`-role account for a verified email with no account (`OIDC_AUTO_CREATE`).
    pub auto_create: bool,
    /// Accept ID tokens without checking their signature (`OIDC_SKIP_SIGNATURE_CHECK`, default
    /// false): only for a provider whose keys can't be read. Logged as a warning at startup.
    pub skip_signature_check: bool,
}

impl OidcConfig {
    fn from_env() -> Option<OidcConfig> {
        let var = |name: &str| std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let issuer = var("OIDC_ISSUER")?;
        let need = |name: &str| var(name).unwrap_or_else(|| panic!("{name} must be set when OIDC_ISSUER is"));
        Some(OidcConfig {
            issuer: issuer.trim_end_matches('/').to_string(),
            client_id: need("OIDC_CLIENT_ID"),
            client_secret: need("OIDC_CLIENT_SECRET"),
            redirect_url: need("OIDC_REDIRECT_URL"),
            label: var("OIDC_LABEL").unwrap_or_else(|| "Sign in with SSO".to_string()),
            auto_create: env_flag("OIDC_AUTO_CREATE", false),
            skip_signature_check: env_flag("OIDC_SKIP_SIGNATURE_CHECK", false),
        })
    }
}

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

impl Config {
    /// The web app's address for links in emails, without a trailing slash: `PUBLIC_URL`, else
    /// the first allowed origin. None when neither is set: a link would have no host.
    pub fn web_url(&self) -> Option<&str> {
        self.public_url.as_deref().or(self.allowed_origins.first().map(String::as_str)).filter(|u| !u.is_empty())
    }
}

/// Splits `ALLOWED_ORIGINS` into origins, without trailing slashes.
pub fn parse_origins(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|o| o.trim().trim_end_matches('/').to_string())
        .filter(|o| !o.is_empty())
        .collect()
}

/// Default minutes between runs of the rules engine.
pub const DEFAULT_POLLING_INTERVAL_MIN: i64 = 60;

/// `POLLING_INTERVAL_MIN`, or the older name `POLLING_INTERVAL` (also minutes), read with `var`.
fn polling_interval_min_from(var: impl Fn(&str) -> Option<String>) -> Result<i64, String> {
    let (name, value) = match (var("POLLING_INTERVAL_MIN"), var("POLLING_INTERVAL")) {
        (Some(value), _) => ("POLLING_INTERVAL_MIN", value),
        (None, Some(value)) => {
            log::warn!("POLLING_INTERVAL is deprecated; rename it to POLLING_INTERVAL_MIN");
            ("POLLING_INTERVAL", value)
        }
        (None, None) => return Ok(DEFAULT_POLLING_INTERVAL_MIN),
    };
    parse_duration_min(&value)
        .filter(|minutes| *minutes >= 1)
        .ok_or_else(|| format!("{name} must be a duration of at least a minute, such as 60, 60m or 1h, not {value:?}"))
}

fn polling_interval_min() -> i64 {
    polling_interval_min_from(|name| std::env::var(name).ok()).unwrap_or_else(|err| panic!("{err}"))
}

impl Config {
    pub fn init() -> Config {
        // Sessions are short access tokens with refresh tokens now (design.md §24.1), set by the
        // access_token_minutes and refresh_*_hours/days settings.
        for old in ["JWT_EXPIRED_IN", "JWT_MAXAGE"] {
            if std::env::var(old).is_ok() {
                log::warn!("{old} is no longer used: set access_token_minutes, refresh_web_hours and refresh_mobile_days in Settings");
            }
        }
        Config {
            database_url: std::env::var("DATABASE_URL").expect("DATABASE_URL must be set"),
            jwt_secret: std::env::var("JWT_SECRET").expect("JWT_SECRET must be set"),
            allowed_origins: parse_origins(&std::env::var("ALLOWED_ORIGINS").unwrap_or_default()),
            public_url: parse_origins(&std::env::var("PUBLIC_URL").unwrap_or_default()).into_iter().next(),
            cookie_secure: env_flag("COOKIE_SECURE", true),
            polling_interval_min: polling_interval_min(),
            max_db_connections: std::env::var("MAX_DB_CONNECTIONS").unwrap_or("200".to_string()).parse()
                .expect("MAX_DB_CONNECTIONS must be a whole number"),
            port: std::env::var("PORT").unwrap_or("8080".to_string()).parse()
                .expect("PORT must be a port number"),
            client_path: std::env::var("CLIENT_PATH").unwrap_or("./client/frontend/build/".to_string()),
            seed_demo_data: env_flag("SEED_DEMO_DATA", false),
            demo_password: std::env::var("DEMO_PASSWORD").ok().filter(|v| !v.trim().is_empty()),
            initial_admin_password: std::env::var("INITIAL_ADMIN_PASSWORD").ok().filter(|v| !v.trim().is_empty()),
            smtp_url: std::env::var("SMTP_URL").ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            tenants: crate::tenancy::parse_tenants(&std::env::var("TENANTS").unwrap_or_default()).unwrap_or_else(|err| panic!("{err}")),
            oidc: OidcConfig::from_env(),
            parcel: ParcelConfig::from_env(),
            allow_private_webhooks: env_flag("ALLOW_PRIVATE_WEBHOOKS", false),
            archive_dir: std::env::var("ARCHIVE_DIR")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| default_archive_dir(&std::env::var("DATABASE_URL").unwrap_or_default())),
            push: crate::push::PushConfig::from_env(),
            control_database_url: std::env::var("CONTROL_DATABASE_URL").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| {
                format!("sqlite://{}", data_dir(&std::env::var("DATABASE_URL").unwrap_or_default()).join("control.db").display())
            }),
            tenant_data_dir: std::env::var("TENANT_DATA_DIR")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| data_dir(&std::env::var("DATABASE_URL").unwrap_or_default())),
            tenant_idle: std::time::Duration::from_secs(60 * std::env::var("TENANT_IDLE_MINUTES").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(30).max(1)),
            smtp_from: std::env::var("SMTP_FROM").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "OpenWMS <wms@localhost>".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_links_use_the_public_url_else_the_first_origin() {
        let mut c = crate::tests::harness::test_config();
        assert_eq!(c.web_url(), Some("https://allowed.example"));
        c.public_url = Some("https://wms.example".to_string());
        assert_eq!(c.web_url(), Some("https://wms.example"));
        c.public_url = None;
        c.allowed_origins.clear();
        assert_eq!(c.web_url(), None, "no host: no link");
    }

    #[test]
    fn the_archive_sits_beside_the_database() {
        assert_eq!(default_archive_dir("sqlite:///data/open_wms.db"), std::path::PathBuf::from("/data/archive"));
        assert_eq!(default_archive_dir("sqlite://data/wms.db?mode=rwc"), std::path::PathBuf::from("data/archive"));
        assert_eq!(default_archive_dir("sqlite::memory:"), std::path::PathBuf::from("archive"));
        assert_eq!(default_archive_dir("postgres://db/wms"), std::path::PathBuf::from("archive"));
        assert_eq!(data_dir("sqlite:///data/open_wms.db"), std::path::PathBuf::from("/data"));
        assert_eq!(data_dir("sqlite::memory:"), std::path::PathBuf::from("."));
    }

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
    fn polling_interval_prefers_the_minutes_name_and_accepts_the_old_one() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string())
        };
        assert_eq!(polling_interval_min_from(env(&[])), Ok(DEFAULT_POLLING_INTERVAL_MIN));
        assert_eq!(polling_interval_min_from(env(&[("POLLING_INTERVAL_MIN", "5")])), Ok(5));
        assert_eq!(polling_interval_min_from(env(&[("POLLING_INTERVAL_MIN", "2h")])), Ok(120));
        assert_eq!(polling_interval_min_from(env(&[("POLLING_INTERVAL", "15")])), Ok(15));
        assert_eq!(polling_interval_min_from(env(&[("POLLING_INTERVAL_MIN", "5"), ("POLLING_INTERVAL", "15")])), Ok(5));
        assert!(polling_interval_min_from(env(&[("POLLING_INTERVAL_MIN", "soon")])).is_err());
        assert!(polling_interval_min_from(env(&[("POLLING_INTERVAL_MIN", "0")])).is_err());
    }

    #[test]
    fn origins_are_split_and_trimmed() {
        assert_eq!(parse_origins(" https://a.example/, http://localhost:5173 ,"), ["https://a.example", "http://localhost:5173"]);
        assert!(parse_origins("").is_empty());
    }
}
