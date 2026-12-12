use crate::common::DbError;
use crate::auth::domain::User;
use argon2::{password_hash::{phc::PasswordHash, PasswordVerifier}, Argon2, PasswordHasher};
use sqlx::{query_as, SqlitePool, query, SqliteConnection};

pub async fn find_user(conn: &mut SqliteConnection, username: String) -> Result<User, DbError> {
    let user = query_as("SELECT * FROM users u WHERE username = ?")
    .bind(username)
    .fetch_one(conn)
    .await?;
    Ok(user)
}

/// The user with this username, if any.
pub async fn find_user_by_username(pool: &SqlitePool, username: &str) -> Result<Option<User>, DbError> {
    Ok(query_as("SELECT * FROM users WHERE username = ?").bind(username).fetch_optional(pool).await?)
}

/// The user a badge belongs to on this device, with the badge's PIN hash.
pub async fn find_user_by_badge(pool: &SqlitePool, badge_code: &str, device_id: &str) -> Result<Option<(User, Option<String>)>, DbError> {
    let pin_hash: Option<(i64, Option<String>)> =
        query_as("SELECT user_id, badge_pin FROM user_devices WHERE badge_code = ? AND device_id = ? AND active")
            .bind(badge_code)
            .bind(device_id)
            .fetch_optional(pool)
            .await?;
    let Some((user_id, pin_hash)) = pin_hash else { return Ok(None) };
    let user: Option<User> = query_as("SELECT * FROM users WHERE id = ?").bind(user_id).fetch_optional(pool).await?;
    Ok(user.map(|user| (user, pin_hash)))
}

/// Hashes a password or PIN with Argon2id.
pub fn hash_secret(secret: &str) -> String {
    Argon2::default()
        .hash_password(secret.as_bytes())
        .expect("Error while hashing secret")
        .to_string()
}

/// Checks a password or PIN against its Argon2 hash. A missing or malformed hash never
/// matches. When there is no hash, a dummy hash is checked instead, so an unknown user or
/// badge takes as long as a wrong password.
pub fn verify_secret(secret: &str, hash: Option<&str>) -> bool {
    static DUMMY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let (hash, real) = match hash {
        Some(hash) => (hash, true),
        None => (DUMMY.get_or_init(|| hash_secret("no such user")).as_str(), false),
    };
    match PasswordHash::new(hash) {
        Ok(parsed) => real && Argon2::default().verify_password(secret.as_bytes(), &parsed).is_ok(),
        Err(_) => {
            log::warn!("Stored credential is not an Argon2 hash; rejecting the login");
            false
        }
    }
}

/// Hashes any badge PINs still stored in plain text (from older data or the demo seed).
pub async fn hash_plaintext_pins(pool: &SqlitePool) -> Result<u64, DbError> {
    let plain: Vec<(i64, String)> = query_as(
        "SELECT id, badge_pin FROM user_devices WHERE badge_pin IS NOT NULL AND badge_pin NOT LIKE '$argon2%'",
    )
    .fetch_all(pool)
    .await?;
    for (id, pin) in &plain {
        query("UPDATE user_devices SET badge_pin = ? WHERE id = ?")
            .bind(hash_secret(pin))
            .bind(id)
            .execute(pool)
            .await?;
    }
    Ok(plain.len() as u64)
}

pub async fn find_all_users(filter: &String, pool: &SqlitePool) -> Result<Vec<User>, DbError> {
    // if ALLOWED_FILTERS.contains(&filter.as_str()) {
    //     filter = &mut String::from("none");
    // }
    let users = if filter == "workers" {
        query_as("SELECT 
        id
        ,username
        ,'' AS password
        ,email_address
        ,first_name
        ,last_name
        ,role
        ,created_at
        ,updated_at
        ,created_by
        ,updated_by
        ,active
         FROM users u WHERE id NOT IN (SELECT user_id FROM workers)")
        .fetch_all(pool)
        .await?    

    } else {
     query_as("SELECT
        id
        ,username
        ,'' AS password
        ,email_address
        ,first_name
        ,last_name
        ,role
        ,created_at
        ,updated_at
        ,created_by
        ,updated_by
        ,active
        FROM users u")
        .fetch_all(pool)
        .await?    
    };
    Ok(users)
}
//
// Create a new user given a username, email, and password (unhashed)
// returns a user object
//
pub async fn create_user(
    conn: &mut SqliteConnection,
    username: String,
    first_name: String,
    last_name: String,
    email: String,
    password: String,
    creator_id: i64,
) -> Result<(), DbError> {
    let hashed_password = hash_secret(&password);
    // Create user object
    query( "INSERT INTO users (username, email_address,first_name, last_name, password, created_by, updated_by) VALUES (?, ?, ?, ?,?,?,?)")
        .bind(&username)
        .bind(email)
        .bind(first_name)
        .bind(last_name)
        .bind(hashed_password)
        .bind(creator_id)
        .bind(creator_id)
        .execute(conn).await?;

    Ok(())
}

/// An active user by id.
pub async fn find_user_by_id(id: i64, pool: &SqlitePool) -> Result<Option<User>, sqlx::Error> {
    query_as("SELECT id, username, password, email_address, role, first_name, last_name, created_at, updated_at, created_by, updated_by, active
        FROM users WHERE id = ? AND active")
        .bind(id)
        .fetch_optional(pool)
        .await
}
