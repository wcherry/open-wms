use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Insertable, QueryableByName, PartialEq, ToSchema
)]
#[diesel(table_name = crate::schema::warehouses)]
pub struct Warehouse {
    pub id: Option<i32>,    
    pub name: String,
    pub created_at: Option<chrono::NaiveDateTime>,
    pub updated_at: Option<chrono::NaiveDateTime>,
    pub created_by: Option<i32>,
    pub updated_by: Option<i32>,
    pub active: Option<bool>,
}

#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Insertable, QueryableByName, PartialEq, ToSchema
)]
#[diesel(table_name = crate::schema::exceptions)]
pub struct Exception {
    pub id: Option<i32>,    
    pub status: String,
    pub message: String,
    pub created_at: Option<chrono::NaiveDateTime>,
    pub updated_at: Option<chrono::NaiveDateTime>,
    pub created_by: Option<i32>,
    pub updated_by: Option<i32>,
    pub active: Option<bool>,
}

#[derive(
    Debug, Clone, Serialize, Deserialize, Queryable, Insertable, QueryableByName, PartialEq, ToSchema
)]
#[diesel(table_name = crate::schema::auth_users)]
pub struct AuthUser {
    pub id: i32,
    pub name: String,
    pub password: String,
    pub email_address: String,
    pub created_at: chrono::NaiveDateTime,
    pub updated_at: chrono::NaiveDateTime,
    pub created_by: i32,
    pub updated_by: i32,
    pub active: bool,
}