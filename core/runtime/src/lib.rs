// Classification: SHARED_ENGINEERING
//! harmonyCare Core runtime (PDR-0003, as amended by PDR-0004; both Proposed).
//!
//! The flow is: HTTP request → identification (K4, development adapter) →
//! policy (K3, development rule table) → execution engine (K5) → Journal
//! append in one PostgreSQL transaction (K1) → synchronous projections (K2)
//! → query API. K12 is structured `tracing` output that stays on the host.
//!
//! The runtime knows no profile concept. Operating profiles plug in through
//! [`profile::Profile`]; a process assembly (the `harmonycare-node` crate) chooses
//! which profiles to compile in.
//!
//! This is a modular monolith: one process, one database, one institution.
//! It runs only in the development environment, on a loopback address, with
//! synthetic data. It is not production software and claims no compliance.

pub mod api;
pub mod app;
pub mod audit;
pub mod config;
pub mod db;
pub mod error;
pub mod execution;
pub mod journal;
pub mod profile;
pub mod projection;
pub mod query;
pub mod telemetry;

/// The software identity written into Journal provenance.
pub const SOURCE: &str = concat!("harmonycare-runtime/", env!("CARGO_PKG_VERSION"));
