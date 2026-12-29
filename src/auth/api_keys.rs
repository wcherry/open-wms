//! API keys for integrations such as an ERP (agent_docs/design.md §15.5). A key is shown once
//! when created; only its SHA-256 hash is stored. Requests send it as `X-Api-Key` (and
//! `X-Tenant` for a tenant other than the default). It acts with its role, recorded as the admin
//! who created it.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{query, query_as, FromRow, SqlitePool};
use utoipa::ToSchema;

use super::jwt_auth::AuthenticatedUser;
use super::rbac;
use crate::common::{FlowError, FlowResult};

pub const KEY_PREFIX: &str = "owms_";

pub fn hash_key(key: &str) -> String {
    hex::encode(Sha256::digest(key.as_bytes()))
}

/// A new random key: the prefix and 64 hex characters (256 bits from the OS RNG via UUID v4).
pub fn generate_key() -> String {
    format!("{KEY_PREFIX}{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub id: i64,
    pub name: String,
    /// The first characters of the key, to tell keys apart
    pub key_prefix: String,
    pub role: String,
    pub created_by: i64,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_used_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyDto {
    pub name: String,
    pub role: String,
}

/// A created key: the only time the key itself is returned.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatedApiKey {
    pub id: i64,
    pub key: String,
    pub message: String,
}

pub async fn authenticate(key: &str, pool: &SqlitePool) -> Result<Option<AuthenticatedUser>, sqlx::Error> {
    if !key.starts_with(KEY_PREFIX) {
        return Ok(None);
    }
    let found: Option<(i64, i64, String)> = query_as("SELECT id, created_by, role FROM api_keys WHERE key_hash = ? AND active
         AND created_by IN (SELECT id FROM users WHERE active)")
        .bind(hash_key(key))
        .fetch_optional(pool)
        .await?;
    let Some((id, user_id, role)) = found else { return Ok(None) };
    query("UPDATE api_keys SET last_used_at = CURRENT_TIMESTAMP WHERE id = ?").bind(id).execute(pool).await?;
    Ok(Some(AuthenticatedUser { user_id, role, api_key_id: Some(id) }))
}

pub async fn find_keys(pool: &SqlitePool) -> Result<Vec<ApiKey>, sqlx::Error> {
    query_as("SELECT id, name, key_prefix, role, created_by, created_at, last_used_at FROM api_keys WHERE active ORDER BY id").fetch_all(pool).await
}

pub async fn create_key(dto: &ApiKeyDto, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<CreatedApiKey> {
    let name = dto.name.trim();
    if name.is_empty() || name.len() > 64 {
        return Err(FlowError::Invalid("A key needs a name of 1 to 64 characters".to_string()));
    }
    if !rbac::is_role(&dto.role) || dto.role == "admin" || dto.role == rbac::CARRIER {
        return Err(FlowError::Invalid(format!("Role {} can't be given to a key; use a role other than admin or carrier", dto.role)));
    }
    if user.api_key_id.is_some() {
        return Err(FlowError::Invalid("An API key can't create keys".to_string()));
    }
    let key = generate_key();
    let id = sqlx::query_scalar::<_, i64>("INSERT INTO api_keys (name, key_prefix, key_hash, role, created_by, updated_by) VALUES (?, ?, ?, ?, ?, ?) RETURNING id")
        .bind(name)
        .bind(&key[..KEY_PREFIX.len() + 8])
        .bind(hash_key(&key))
        .bind(&dto.role)
        .bind(user.user_id)
        .bind(user.user_id)
        .fetch_one(pool)
        .await?
        ;
    Ok(CreatedApiKey { id, key, message: "Copy the key now: it won't be shown again".to_string() })
}

pub async fn revoke_key(id: i64, user: &AuthenticatedUser, pool: &SqlitePool) -> FlowResult<()> {
    let changed = query("UPDATE api_keys SET active = false, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ? AND active")
        .bind(user.user_id)
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected();
    if changed == 0 {
        return Err(FlowError::NotFound(format!("API key {id}")));
    }
    Ok(())
}
