// Classification: SHARED_ENGINEERING
//! The seam through which an Operating Profile extends the Core (TPS §13.1).
//!
//! A profile brings its ontology extensions, internal workflows on K5, a role
//! catalogue and default K3 policies, and its surfaces. In this slice that
//! means: command specifications and their decoding and decisions, Journal
//! projections, database migrations for its own tables, default policy rules,
//! and read-only HTTP routes. The Core never names a profile concept.
//!
//! Profiles are compiled into the process here. TPS §5.6 and §13.1 describe
//! profiles as signed K11 packages admitted by institution policy; that
//! packaging is not built (OD-017).

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::Router;
use chrono::{DateTime, Utc};
use harmonycare_domain::engine::{CommandSpec, Rejection};
use harmonycare_domain::identity::Actor;
use harmonycare_domain::journal::{EventDraft, JournalEvent};
use harmonycare_domain::policy::PolicyRule;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::migrate::Migration;

use crate::api::AppState;
use crate::error::StoreError;

/// A boxed, sendable future, so that the seam stays object-safe.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Lowest migration version a profile may use. Versions below it are the
/// Core's. Each profile reserves its own range above it.
pub const PROFILE_MIGRATION_FLOOR: i64 = 1000;

/// An Operating Profile, as compiled into this process.
pub trait Profile: Send + Sync + fmt::Debug {
    /// The profile's namespace prefix, for example `profile.hospital`.
    fn namespace(&self) -> &'static str;

    /// Migrations for the profile's own tables, all at or above
    /// [`PROFILE_MIGRATION_FLOOR`].
    fn migrations(&self) -> Vec<Migration>;

    /// The commands the profile offers.
    fn commands(&self) -> Vec<CommandSpec>;

    /// Decodes a command body (structure only). Called before policy.
    fn decode(&self, command: &str, body: &Value) -> Result<Box<dyn PreparedCommand>, Rejection>;

    /// The profile's Journal projections.
    fn projections(&self) -> Vec<Arc<dyn Projection>>;

    /// The profile's default K3 rules.
    fn policy_rules(&self) -> Vec<PolicyRule>;

    /// Read-only routes, mounted on the Core API router.
    fn routes(&self) -> Router<AppState>;
}

/// What a command's decision needs from the engine.
#[derive(Debug, Clone, Copy)]
pub struct DecideContext<'a> {
    pub actor: &'a Actor,
    pub spec: &'a CommandSpec,
    /// The record time the resulting events will carry. Read once, under
    /// the Journal head lock.
    pub now: DateTime<Utc>,
}

/// The events an accepted command appends, and the result returned to the
/// client in its receipt.
#[derive(Debug, Clone)]
pub struct Decision {
    pub drafts: Vec<EventDraft>,
    pub result: Value,
}

#[derive(Debug, thiserror::Error)]
pub enum DecideError {
    #[error(transparent)]
    Rejected(Rejection),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<Rejection> for DecideError {
    fn from(r: Rejection) -> Self {
        Self::Rejected(r)
    }
}

impl From<sqlx::Error> for DecideError {
    fn from(e: sqlx::Error) -> Self {
        Self::Store(StoreError::Database(e))
    }
}

/// A decoded command, ready to be validated and decided.
pub trait PreparedCommand: Send + Sync + fmt::Debug {
    /// Stateless validation. Called after a policy permit.
    fn validate(&self) -> Result<(), Rejection>;

    /// Decides against current state, inside the transaction that holds the
    /// Journal head lock. Must not write: the engine appends the events.
    fn decide<'a>(
        &'a self,
        ctx: DecideContext<'a>,
        conn: &'a mut PgConnection,
    ) -> BoxFuture<'a, Result<Decision, DecideError>>;
}

/// A read model folded from the Journal (TPS §21.1). Each projection has its
/// own checkpoint, which the Core advances.
pub trait Projection: Send + Sync + fmt::Debug {
    /// Unique, namespaced checkpoint name.
    fn name(&self) -> &'static str;

    /// Applies one event. Events the projection does not use are ignored.
    fn apply<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        event: &'a JournalEvent,
    ) -> BoxFuture<'a, Result<(), StoreError>>;

    /// Deletes the projection's rows, before a rebuild.
    fn reset<'a>(&'a self, conn: &'a mut PgConnection) -> BoxFuture<'a, Result<(), StoreError>>;
}
