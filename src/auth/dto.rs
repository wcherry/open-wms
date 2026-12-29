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
    /// "access" for an access token (design.md §24.1). Older long-lived tokens have none and are
    /// refused.
    #[serde(default)]
    pub typ: String,
    /// The sign-in (refresh token family) the token belongs to, so logging out ends it.
    #[serde(default)]
    pub sid: String,
}

pub const ACCESS_TOKEN: &str = "access";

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
    /// The refresh token, for handhelds and other API clients; the web app gets it as an
    /// HttpOnly cookie instead (design.md §24.1).
    #[serde(rename = "refreshToken", skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    /// Seconds until the access token expires: refresh before then.
    #[serde(rename = "expiresIn")]
    pub expires_in: i64,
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

/// The caller's own name and email (`PUT /api/me`).
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProfileUpdateDto {
    pub first_name: String,
    pub last_name: String,
    pub email_address: String,
}

/// A new password for the caller (`PUT /api/me/password`): the current one proves it's them.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PasswordChangeDto {
    pub current_password: String,
    pub new_password: String,
}
