//! Role-based access control (agent_docs/design.md §15.2).
//!
//! A user has one role (`users.role`). Each role grants a set of permissions; admin has them
//! all. An active worker record also grants floor work, whatever the role, so badge users keep
//! working as before. Handlers call [`require`] (or [`require_floor`] for floor work).

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use utoipa::ToSchema;

use crate::auth::jwt_auth::AuthenticatedUser;
use crate::common::ServiceError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Permission {
    /// Register users, change roles, list users
    ManageUsers,
    /// Settings, warehouses, storage, docks and the floor map
    ManageSettings,
    /// API keys, integration webhooks and notification webhooks
    ManageIntegrations,
    /// Create loads and ASNs, sync items, cancel picks, build load schedules, carriers
    ManageOperations,
    /// Resolve exceptions
    ResolveExceptions,
    /// Schedule and cancel cycle counts
    ManageCounts,
    /// Assign and resolve maintenance issues
    ManageMaintenance,
    /// Workers, badges, shift schedules and timesheet exports
    ManageWorkforce,
    /// Inventory valuation
    ViewFinancials,
    /// Move loads, receive, put away, pick, count, gate check-in, report issues
    FloorWork,
    /// Approve or reject stock adjustments that wait for approval (design.md §16.3)
    ApproveAdjustments,
    /// Place and release inventory holds; edit QC rules (design.md §16.4)
    ManageQuality,
    /// Book, move and cancel dock appointments in the carrier portal (design.md §19.1)
    BookAppointments,
    /// Authorize, cancel and close RMAs; start, close and cancel vendor returns (design.md §18)
    ManageReturns,
}

use Permission::*;

impl Permission {
    pub const ALL: [Permission; 14] = [
        ManageUsers, ManageSettings, ManageIntegrations, ManageOperations, ResolveExceptions, ManageCounts, ManageMaintenance,
        ManageWorkforce, ViewFinancials, FloorWork, ApproveAdjustments, ManageQuality, BookAppointments, ManageReturns,
    ];
}

/// A role and what it may do.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RoleInfo {
    pub role: &'static str,
    pub description: &'static str,
    pub permissions: Vec<Permission>,
}

/// Every role, most powerful first.
/// A user from a carrier company, scoped to it (design.md §19.1): only the carrier portal's
/// endpoints, never the staff ones (see `jwt_auth`).
pub const CARRIER: &str = "carrier";

/// The role of an API key for BI tools: it may read `/api/reporting` and nothing else (design.md §22.3).
pub const REPORTING: &str = "reporting";

pub const ROLES: [(&str, &str, &[Permission]); 9] = [
    ("admin", "Everything", &Permission::ALL),
    (
        "supervisor",
        "Runs the floor: loads, exceptions, counts, adjustments, holds and QC, returns, maintenance, people and reports; no users, settings or integrations",
        &[
            ManageOperations, ResolveExceptions, ManageCounts, ManageMaintenance, ManageWorkforce, ViewFinancials, FloorWork, ApproveAdjustments, ManageQuality,
            BookAppointments, ManageReturns,
        ],
    ),
    ("receiver", "Receives, puts away, counts and checks trucks in", &[FloorWork]),
    ("picker", "Picks and loads outbound loads, counts", &[FloorWork]),
    ("maintenance", "Works maintenance issues", &[ManageMaintenance]),
    ("hr", "Workers, badges, schedules and timesheets", &[ManageWorkforce]),
    ("user", "Read only; an active worker record adds floor work", &[]),
    (CARRIER, "A carrier company's user: books dock appointments for its loads in the carrier portal, nothing else", &[BookAppointments]),
    (REPORTING, "An API key for BI tools: reads the reporting views and KPIs, nothing else; keys only", &[]),
];

pub fn is_role(role: &str) -> bool {
    ROLES.iter().any(|(r, _, _)| *r == role)
}

/// The role's permissions; an unknown role has none.
pub fn permissions(role: &str) -> &'static [Permission] {
    ROLES.iter().find(|(r, _, _)| *r == role).map(|(_, _, p)| *p).unwrap_or(&[])
}

pub fn role_infos() -> Vec<RoleInfo> {
    ROLES.iter().map(|(role, description, p)| RoleInfo { role, description, permissions: p.to_vec() }).collect()
}

pub fn has(user: &AuthenticatedUser, permission: Permission) -> bool {
    permissions(&user.role).contains(&permission)
}

fn forbidden(user: &AuthenticatedUser, what: &str) -> actix_web::Error {
    log::info!("User {} ({}) may not {what}", user.user_id, user.role);
    ServiceError::Forbidden(format!("Your role ({}) may not {what}", user.role)).into()
}

fn describe(permission: Permission) -> &'static str {
    match permission {
        ManageUsers => "manage users",
        ManageSettings => "change settings",
        ManageIntegrations => "manage integrations",
        ManageOperations => "manage loads and items",
        ResolveExceptions => "resolve exceptions",
        ManageCounts => "manage cycle counts",
        ManageMaintenance => "manage maintenance issues",
        ManageWorkforce => "manage workers and schedules",
        ViewFinancials => "see financial reports",
        FloorWork => "do floor work",
        ApproveAdjustments => "approve stock adjustments",
        ManageQuality => "place or release holds and edit QC rules",
        BookAppointments => "book dock appointments",
        ManageReturns => "manage returns and vendor returns",
    }
}

/// Fails with 403 unless the user's role has the permission.
pub fn require(user: &AuthenticatedUser, permission: Permission) -> Result<(), actix_web::Error> {
    if has(user, permission) { Ok(()) } else { Err(forbidden(user, describe(permission))) }
}

/// Whether the user has an active worker record.
pub async fn is_worker(user: &AuthenticatedUser, pool: &SqlitePool) -> Result<bool, actix_web::Error> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM workers WHERE user_id = ? AND active)")
        .bind(user.user_id)
        .fetch_one(pool)
        .await
        .map_err(|err| ServiceError::InternalServerError(err.to_string()).into())
}

/// Floor work: the FLOOR_WORK permission, or an active worker record.
pub async fn require_floor(user: &AuthenticatedUser, pool: &SqlitePool) -> Result<(), actix_web::Error> {
    if has(user, FloorWork) || is_worker(user, pool).await? {
        Ok(())
    } else {
        Err(forbidden(user, describe(FloorWork)))
    }
}

/// Floor work, or one of the other permissions (e.g. maintenance staff reporting an issue).
pub async fn require_floor_or(user: &AuthenticatedUser, permission: Permission, pool: &SqlitePool) -> Result<(), actix_web::Error> {
    if has(user, permission) { Ok(()) } else { require_floor(user, pool).await }
}

/// The permissions a user has, including floor work from a worker record.
pub async fn effective_permissions(user: &AuthenticatedUser, pool: &SqlitePool) -> Result<Vec<Permission>, actix_web::Error> {
    let mut granted = permissions(&user.role).to_vec();
    if !granted.contains(&FloorWork) && is_worker(user, pool).await? {
        granted.push(FloorWork);
    }
    Ok(granted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_has_everything_and_unknown_roles_nothing() {
        assert_eq!(permissions("admin"), &Permission::ALL);
        assert!(permissions("supervisor").contains(&ResolveExceptions));
        assert!(!permissions("supervisor").contains(&ManageSettings));
        assert!(permissions("hr").contains(&ManageWorkforce));
        assert!(permissions("nobody").is_empty());
        assert!(is_role("picker") && !is_role("root"));
    }
}
