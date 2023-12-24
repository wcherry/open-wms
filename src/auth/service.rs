use crate::common::DbError;
use crate::model::AuthUser;
use sqlx::{MySqlPool, query, query_as};

pub async fn find_user(pool: &MySqlPool, username: String) -> Result<AuthUser, DbError> {
    let user = query_as(
        "SELECT 
    u.id,
    u.name,
    u.password,
    u.email_address,
    u.created_at,
    u.updated_at,
    u.created_by,
    u.updated_by,
    u.active
FROM auth_users u 
WHERE name = ?",
    )
    .bind(username)
    .fetch_one(pool).await?;
    Ok(user)
}

////
//// Create a new user given a username, email, and password (unhashed)
//// returns a user object
//// 
// pub fn create_user(
//     conn: &mut MysqlConnection,
//     username: String,
//     email: String,
//     password: String,
// ) -> Result<(), DbError> {
//     let salt = SaltString::generate(&mut OsRng);
//     let hashed_password = Argon2::default()
//         .hash_password(password.as_bytes(), &salt)
//         .expect("Error while hashing password")
//         .to_string();
//     // Create user object
//     sql_query( "INSERT INTO auth_users (name, email_address,password) VALUES (?, ?, ?)")
//         .bind::<VarChar, _>(&username)
//         .bind::<VarChar, _>(email)
//         .bind::<VarChar, _>(hashed_password)
//         .execute(conn)?;

//     Ok(())
// }
