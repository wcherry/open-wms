//! Database migrations.
//!
//! `migrations/` holds the schema and required bootstrap data; it is applied on every
//! startup. `migrations/seed/` holds demo data for development and is applied only when
//! `SEED_DEMO_DATA=true`. Both are embedded into the binary at compile time.

use log::{info, warn};
use sqlx::SqlitePool;
use sqlx::migrate::{MigrateError, Migrator};

/// Version of the demo-data migration in `migrations/seed/`.
const DEMO_DATA_VERSION: i64 = 9000;

/// Brings the schema up to date, then loads demo data if requested.
pub async fn run_migrations(pool: &SqlitePool, seed_demo_data: bool) -> Result<(), MigrateError> {
    // The schema and demo-data migrations share the `_sqlx_migrations` table, so each
    // migrator must tolerate versions that were recorded by the other one.
    let mut schema: Migrator = sqlx::migrate!("./migrations");
    schema.set_ignore_missing(true);
    schema.run(pool).await?;
    info!("Database schema is up to date");

    if seed_demo_data {
        seed_demo_data_once(pool).await?;
    }
    Ok(())
}

/// Loads the demo data, but only into a database that has no users yet, so it never
/// collides with real data or with a database that was populated by hand.
async fn seed_demo_data_once(pool: &SqlitePool) -> Result<(), MigrateError> {
    let already_seeded: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM _sqlx_migrations WHERE version = ?)")
            .bind(DEMO_DATA_VERSION)
            .fetch_one(pool)
            .await?;
    if already_seeded {
        return Ok(());
    }

    let has_users: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users)")
        .fetch_one(pool)
        .await?;
    if has_users {
        warn!("SEED_DEMO_DATA is set, but the database already has users; skipping demo data");
        return Ok(());
    }

    let mut demo: Migrator = sqlx::migrate!("./migrations/seed");
    demo.set_ignore_missing(true);
    demo.run(pool).await?;
    info!("Loaded demo data");
    Ok(())
}
