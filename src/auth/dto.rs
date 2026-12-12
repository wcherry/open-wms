#![allow(non_snake_case)]

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::domain::User;
#[derive(Debug, Serialize, Deserialize)]
pub struct TokenClaims {
    pub sub: String,
    pub iat: usize,
    pub exp: usize,
    pub role: String,
    pub tenant_id: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RegisterUserDto {
    pub username: String,
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LoginRequestDto {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePinLoginRequestDto {
    pub badge_code: String,
    pub badge_pin: String,
    pub device_id: String,
}



#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct LoginResponseDto {
    // {"status": "success", "token": token, "user": user, "permissions": [...], "tenant": "default"}
    pub status: String,
    pub token: String,
    pub user: User,
    /// What the user may do (design.md §15.2)
    pub permissions: Vec<super::rbac::Permission>,
    /// The tenant the token is for
    pub tenant: String,
}

/// The caller, with what they may do.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MeDto {
    pub user: User,
    pub permissions: Vec<super::rbac::Permission>,
    pub tenant: String,
    pub is_worker: bool,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RoleChangeDto {
    pub role: String,
}
