use crate::common::DbError;
use crate::auth::domain::User;
use argon2::{password_hash::SaltString, Argon2, PasswordHasher};
use rand_core::OsRng;
use sqlx::{query_as, SqlitePool, query, SqliteConnection};

pub async fn find_user(conn: &mut SqliteConnection, username: String) -> Result<User, DbError> {
    let user = query_as("SELECT * FROM users u WHERE username = ?")
    .bind(username)
    .fetch_one(conn)
    .await?;
    Ok(user)
}

pub async fn find_user_by_badge(pool: &SqlitePool, badge_code: String, badge_pin: String, device_id: String) -> Result<User, DbError> {
    let user = query_as("SELECT u.* FROM user_devices d JOIN users u ON d.user_id = u.id WHERE badge_code = ? AND badge_pin = ? AND device_id = ?")
    .bind(badge_code)
    .bind(badge_pin)
    .bind(device_id)
    .fetch_one(pool)
    .await?;
    Ok(user)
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
    let salt = SaltString::generate(&mut OsRng);
    let hashed_password = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("Error while hashing password")
        .to_string();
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
