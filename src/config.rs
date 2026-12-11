#[derive(Debug, Clone)]

/// The configuration file, reads the environment to specify enviornment spcific
/// settings. Add addtional settings as required.
pub struct Config {
    pub database_url: String,
    pub polling_interval: i64,
    pub jwt_secret: String,
    pub jwt_expires_in: String,
    pub jwt_maxage: i32,
    pub max_db_connections: u32,
    pub port: u16,
    pub client_path: String,
    /// Load the demo data in migrations/seed/ into an empty database (development only).
    pub seed_demo_data: bool,
}

impl Config {
    pub fn init() -> Config {
        let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
        let jwt_secret = std::env::var("JWT_SECRET").expect("JWT_SECRET must be set");
        let jwt_expires_in = std::env::var("JWT_EXPIRED_IN").expect("JWT_EXPIRED_IN must be set");
        let jwt_maxage = std::env::var("JWT_MAXAGE").expect("JWT_MAXAGE must be set");
        let polling_interval = std::env::var("POLLING_INTERVAL").unwrap_or("60".to_string());
        let max_db_connections = std::env::var("MAX_DB_CONNECTIONS").unwrap_or("200".to_string());
        let port = std::env::var("PORT").unwrap_or("8080".to_string());
        let client_path = std::env::var("CLIENT_PATH").unwrap_or("./client/frontend/build/".to_string());
        let seed_demo_data = std::env::var("SEED_DEMO_DATA")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
            .unwrap_or(false);
        Config {
            database_url,
            polling_interval: polling_interval.parse::<i64>().unwrap(),
            max_db_connections: max_db_connections.parse::<u32>().unwrap(),
            port: port.parse::<u16>().unwrap(),
            jwt_secret,
            jwt_expires_in,
            jwt_maxage: jwt_maxage.parse::<i32>().unwrap(),
            client_path,
            seed_demo_data,
        }
    }
}
