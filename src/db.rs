//! Database migrations.
//!
//! `migrations/` holds the schema and required bootstrap data; it is applied on every
//! startup. `migrations/seed/` holds demo data for development and is applied only when
//! `SEED_DEMO_DATA=true`. Both are embedded into the binary at compile time.

use log::{info, warn};
use sqlx::SqlitePool;
use sqlx::migrate::{MigrateError, Migration, Migrator};

/// Version of the first demo-data migration in `migrations/seed/`.
const DEMO_DATA_VERSION: i64 = 9000;

/// Brings the schema up to date, then loads demo data if requested. Returns true when the demo
/// data was loaded into an empty database just now.
pub async fn run_migrations(pool: &SqlitePool, seed_demo_data: bool) -> Result<bool, MigrateError> {
    // The schema and demo-data migrations share the `_sqlx_migrations` table, so each
    // migrator must tolerate versions that were recorded by the other one.
    let mut schema: Migrator = sqlx::migrate!("./migrations");
    schema.set_ignore_missing(true);
    schema.run(pool).await?;
    info!("Database schema is up to date");

    let fresh_demo = if seed_demo_data { seed_demo_data_once(pool).await? } else { false };

    // Items without a base unit (created before units of measure, or demo data) get one
    // (agent_docs/design.md §16.2).
    let mut conn = pool.acquire().await?;
    let units = crate::inventory::uom::ensure_base_units(&mut conn)
        .await
        .map_err(|err| MigrateError::Execute(sqlx::Error::Protocol(format!("adding base units: {err}"))))?;
    drop(conn);
    if units > 0 {
        info!("Gave {units} items their base unit of measure");
    }

    // Stock that has no ledger rows yet (it existed before the ledger, or is demo data) gets
    // its opening balance (agent_docs/design.md §16.1).
    let opened = crate::inventory::ledger::backfill(pool)
        .await
        .map_err(|err| MigrateError::Execute(sqlx::Error::Protocol(format!("opening inventory balances: {err}"))))?;
    if opened > 0 {
        info!("Gave {opened} lots their opening ledger balance");
    }

    // The old floor maps become published layouts (agent_docs/design.md §25).
    let layouts = crate::layout::migrate::migrate_floor_maps(pool)
        .await
        .map_err(|err| MigrateError::Execute(sqlx::Error::Protocol(format!("moving floor maps into layouts: {err}"))))?;
    if layouts > 0 {
        info!("Moved {layouts} floor maps into layouts");
    }

    // Work already pending (docked pallets, received pallets, due counts) gets its task
    // (agent_docs/design.md §21.1). The same sync keeps them in step afterwards.
    let mut conn = pool.acquire().await.map_err(MigrateError::Execute)?;
    crate::tasks::floor::sync_floor_tasks(&mut conn, None, 0)
        .await
        .map_err(|err| MigrateError::Execute(sqlx::Error::Protocol(format!("creating floor tasks: {err}"))))?;
    drop(conn);

    // Badge PINs are stored as Argon2 hashes (T21); hash any that were stored in plain text.
    let hashed = crate::auth::service::hash_plaintext_pins(pool)
        .await
        .map_err(|err| MigrateError::Execute(sqlx::Error::Protocol(format!("hashing badge PINs: {err}"))))?;
    if hashed > 0 {
        info!("Hashed {hashed} plain-text badge PINs");
    }
    Ok(fresh_demo)
}

/// Gives every user the same password: the demo users, straight after the demo data loaded into an
/// empty database (`DEMO_PASSWORD`). Never called for a database with real users.
pub async fn set_demo_passwords(pool: &SqlitePool, password: &str) -> Result<u64, sqlx::Error> {
    let done = sqlx::query("UPDATE users SET password = ?")
        .bind(crate::auth::service::hash_secret(password))
        .execute(pool)
        .await?;
    Ok(done.rows_affected())
}

/// Creates user `admin` with this password and the admin role in a database that has no users,
/// so a new tenant can be signed into (`INITIAL_ADMIN_PASSWORD`). Returns whether it did.
pub async fn create_initial_admin(pool: &SqlitePool, password: &str) -> Result<bool, sqlx::Error> {
    let done = sqlx::query(
        "INSERT INTO users (username, email_address, first_name, last_name, role, password)
         SELECT 'admin', 'admin@localhost', 'Admin', '', 'admin', ?
         WHERE NOT EXISTS (SELECT 1 FROM users)",
    )
    .bind(crate::auth::service::hash_secret(password))
    .execute(pool)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Loads the demo data. A database that already has the demo data gets any newer demo-data
/// files; otherwise the demo data is loaded only into a database with no users yet, so it
/// never collides with real data or with a database that was populated by hand.
///
/// Demo-data files that were already applied are not checked again. They are only ever run
/// once, and an old file may be edited to keep working with a newer schema (for example,
/// `9000` names its `timeclock` columns because `0003` added one).
async fn seed_demo_data_once(pool: &SqlitePool) -> Result<bool, MigrateError> {
    let applied: Vec<i64> = sqlx::query_scalar("SELECT version FROM _sqlx_migrations")
        .fetch_all(pool)
        .await?;

    if !applied.contains(&DEMO_DATA_VERSION) {
        let has_users: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users)")
            .fetch_one(pool)
            .await?;
        if has_users {
            warn!("SEED_DEMO_DATA is set, but the database already has users; skipping demo data");
            return Ok(false);
        }
    }

    let pending: Vec<Migration> = sqlx::migrate!("./migrations/seed")
        .iter()
        .filter(|m| !applied.contains(&m.version))
        .cloned()
        .collect();
    let fresh = !applied.contains(&DEMO_DATA_VERSION);
    if pending.is_empty() {
        return Ok(false);
    }

    let mut demo = Migrator::with_migrations(pending);
    demo.set_ignore_missing(true);
    demo.run(pool).await?;
    info!("Loaded demo data");
    Ok(fresh)
}

/// Every write transaction starts here: it takes the write lock at once (`BEGIN IMMEDIATE`).
/// A deferred transaction (`pool.begin()`) that reads and then writes fails at once with
/// "database is locked" if another connection wrote in between, and the busy timeout can't
/// help it; this way the second writer waits for the first (KI-115).
pub async fn begin_write(pool: &sqlx::SqlitePool) -> Result<sqlx::Transaction<'static, sqlx::Sqlite>, sqlx::Error> {
    pool.begin_with("BEGIN IMMEDIATE").await
}
