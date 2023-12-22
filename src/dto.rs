use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[allow(non_snake_case)]
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UserDto {
    pub id: i32,
    /// Username of the user
    pub name: String,
    /// Email address of the user
    pub emailAddress: String,
    /// METADATA: is the record still active (soft-delete)
    pub active: bool,
}

impl std::convert::From<crate::model::AuthUser> for UserDto {
    fn from(user: crate::model::AuthUser) -> Self {
        UserDto {
            id: user.id,
            name: user.name,
            emailAddress: user.email_address,
            active: user.active,
        }
    }
}

#[allow(non_snake_case)]
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExceptionDto {
    pub id: Option<i32>,    
    /// The author of the language, authors may create several languages
    pub status: String,
    /// The language, only one author per language 
    pub message: String,
    /// METADATA: creation date & time
    pub timestamp: Option<chrono::NaiveDateTime>,
    // /// METADATA: last updated date & time
    // pub updatedAt: Option<chrono::NaiveDateTime>,
    // /// METADATA: creator user-id
    // pub createdBy: Option<i32>,
    // /// METADATA: updateor user-id
    // pub updatedBy: Option<i32>,
    // /// METADATA: is the record still active (soft-delete)
    // pub active: Option<bool>,
}

impl std::convert::From<crate::model::Exception> for ExceptionDto {
    fn from(o: crate::model::Exception) -> Self {
        ExceptionDto {
            id: o.id,
            status: o.status,
            message: o.message,
            timestamp: o.created_at,
            // updatedAt: o.updated_at,
            // createdBy: o.created_by,
            // updatedBy: o.updated_by,
            // active: o.active,
        }
    }
}

// impl std::convert::Into<crate::model::Exception> for ExceptionDto{
//     fn into(self) -> crate::model::Exception {
//         crate::model::Exception {
//             id: self.id,
//             author: self.author,
//             language: self.language,
//             created_at: self.createdAt,
//             updated_at: self.updatedAt,
//             created_by: self.createdBy,
//             updated_by: self.updatedBy,
//             active: self.active,
//         }
//     }
// }
