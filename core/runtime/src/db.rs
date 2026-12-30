// Classification: SHARED_ENGINEERING
//! PostgreSQL connection pool and the merged migration history.
//!
//! The Core's migrations (`core/runtime/migrations`, versions below 1000) and
//! each compiled-in profile's migrations (1000 and above) form one ordered
//! history in one `_sqlx_migrations` table. Applied migrations are never
//! edited; changes are new, forward-only migrations.
//!
//! Connections are unencrypted because the slice runs against a loopback
//! development database. TPS §31.2 requires TLS 1.3 in transit; that is open
//! work for any non-development deployment.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::migrate::{MigrateError, Migration, Migrator};
use sqlx::postgres::PgPoolOptions;

use crate::config::DatabaseConfig;
use crate::error::StoreError;
use crate::profile::{PROFILE_MIGRATION_FLOOR, Profile};

/// The Core's migrations, embedded at build time.
pub static CORE_MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Builds the one migration history for the Core and the given profiles.
pub fn migrator(profiles: &[Arc<dyn Profile>]) -> Result<Migrator, StoreError> {
    let mut all: Vec<Migration> = CORE_MIGRATOR.iter().cloned().collect();
    if let Some(m) = all.iter().find(|m| m.version >= PROFILE_MIGRATION_FLOOR) {
        return Err(StoreError::inconsistent(format!(
            "Core migration {} is in the profile range",
            m.version
        )));
    }
    for profile in profiles {
        for m in profile.migrations() {
            if m.version < PROFILE_MIGRATION_FLOOR {
                return Err(StoreError::inconsistent(format!(
                    "profile {} migration {} is below {PROFILE_MIGRATION_FLOOR}",
                    profile.namespace(),
                    m.version
                )));
            }
            all.push(m);
        }
    }
    let mut versions = HashSet::new();
    for m in &all {
        if !versions.insert(m.version) {
            return Err(StoreError::inconsistent(format!(
                "migration version {} is declared twice",
                m.version
            )));
        }
    }
    Ok(Migrator::with_migrations(all))
}

pub async fn connect(database: &DatabaseConfig) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(database.max_connections)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(database.options().clone())
        .await
}

pub async fn migrate(pool: &PgPool, migrator: &Migrator) -> Result<(), MigrateError> {
    migrator.run(pool).await
}
