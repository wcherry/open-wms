#![allow(non_snake_case)]

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

// Types that have defined converters
use crate::model::User;

#[derive(Debug, Serialize, Deserialize)]
pub struct TokenClaims {
    pub sub: String,
    pub iat: usize,
    pub exp: usize,
    pub role: String,
    pub tenant_id: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterUserDto {
    pub name: String,
    pub email: String,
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
    // {"status": "success", "token": token, "user": user}
    pub status: String,
    pub token: String,
    pub user: User,
}
