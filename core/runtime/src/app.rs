// Classification: SHARED_ENGINEERING
//! Process wiring and the startup sequence.
//!
//! Startup fails closed. Before serving, it:
//! 1. builds the development identity and policy adapters, which exist only
//!    for the development environment, from the Core's rules and every
//!    profile's default rules;
//! 2. checks the command catalogue (namespaced names, declared compensation
//!    for A1 and A3);
//! 3. connects to PostgreSQL and applies the merged migration history;
//! 4. creates the Journal head on first start, or refuses a Journal owned by
//!    another institution (S1);
//! 5. verifies the entire hash chain, upcasting legacy events, and refuses
//!    to serve if it is broken;
//! 6. brings every projection up to the Journal head.

use std::sync::Arc;

use axum::Router;
use harmonycare_domain::engine::CatalogueError;
use harmonycare_domain::identity::{Actor, Authenticator, DevAdapterError, DevIdentityAdapter};
use harmonycare_domain::policy::{DevRolePolicy, PolicyDecisionPoint, core_rules};
use sqlx::PgPool;
use tracing::{info, warn};

use crate::api::{self, AppState};
use crate::config::Config;
use crate::error::StoreError;
use crate::execution::Core;
use crate::journal::{self, JournalHead};
use crate::profile::Profile;
use crate::{db, projection};

#[derive(Debug, thiserror::Error)]
pub enum StartupError {
    #[error(transparent)]
    Adapter(#[from] DevAdapterError),
    #[error("invalid command catalogue: {0}")]
    Catalogue(#[from] CatalogueError),
    #[error("cannot connect to PostgreSQL: {0}")]
    Connect(#[source] sqlx::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// What a process assembles: the compiled-in profiles and the synthetic
/// development actors.
#[derive(Debug, Clone)]
pub struct NodeSpec {
    pub profiles: Vec<Arc<dyn Profile>>,
    pub dev_actors: Vec<Actor>,
}

#[derive(Debug, Clone)]
pub struct App {
    core: Core,
    authenticator: Arc<dyn Authenticator>,
    profiles: Vec<Arc<dyn Profile>>,
    verified_head: JournalHead,
}

impl App {
    pub async fn start(config: &Config, spec: NodeSpec) -> Result<Self, StartupError> {
        let authenticator: Arc<dyn Authenticator> = Arc::new(DevIdentityAdapter::new(
            config.environment,
            spec.dev_actors,
        )?);
        let mut rules = core_rules();
        for profile in &spec.profiles {
            rules.extend(profile.policy_rules());
        }
        let policy: Arc<dyn PolicyDecisionPoint> =
            Arc::new(DevRolePolicy::new(config.environment, rules)?);
        warn!(
            environment = %config.environment,
            "DEVELOPMENT ONLY: identity is asserted without a secret and policy is a static role \
             table; synthetic data only; not for clinical or production use"
        );
        let migrator = db::migrator(&spec.profiles)?;

        let pool = db::connect(&config.database)
            .await
            .map_err(StartupError::Connect)?;
        let core = Core::new(
            pool.clone(),
            config.institution.clone(),
            policy,
            &spec.profiles,
        )?;
        db::migrate(&pool, &migrator)
            .await
            .map_err(StoreError::from)?;
        journal::initialise(&pool, &config.institution).await?;
        let verified_head = journal::verify(&pool, &config.institution).await?;
        projection::ensure_checkpoints(&pool, core.projections()).await?;
        let replayed = projection::catch_up(&pool, core.projections()).await?;
        info!(
            institution = %config.institution,
            sequence = verified_head.sequence,
            hash = %verified_head.hash,
            profiles = spec.profiles.len(),
            commands = core.catalogue().len(),
            projection_events_replayed = replayed,
            "Journal verified; harmonyCare Core development node ready"
        );

        Ok(Self {
            core,
            authenticator,
            profiles: spec.profiles,
            verified_head,
        })
    }

    pub fn router(&self) -> Router {
        api::router(
            AppState {
                core: self.core.clone(),
                authenticator: Arc::clone(&self.authenticator),
            },
            self.profiles.iter().map(|p| p.routes()).collect(),
        )
    }

    pub fn core(&self) -> &Core {
        &self.core
    }

    pub fn pool(&self) -> &PgPool {
        self.core.pool()
    }

    /// The Journal head as verified at startup.
    pub fn verified_head(&self) -> &JournalHead {
        &self.verified_head
    }

    /// Closes every database connection. Committed data is already durable.
    pub async fn close(&self) {
        self.core.pool().close().await;
    }
}
