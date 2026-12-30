// Classification: SHARED_ENGINEERING
//! The harmonyCare development node: which profiles this process compiles in,
//! and which synthetic actors the development identity adapter knows.
//!
//! This crate is assembly only. Core logic lives in `core/`, profile logic in
//! `profiles/`. Development only: synthetic actors, loopback, synthetic data.

use std::sync::Arc;

use harmonycare_domain::identity::{Actor, ActorKind};
use harmonycare_domain::policy::JOURNAL_READER;
use harmonycare_hospital_ops_registry::{HospitalOpsRegistry, names};
use harmonycare_runtime::app::NodeSpec;

/// The synthetic development actors. Their `synthetic-` ids mark them as
/// such (OD-011); they represent no real person.
///
/// | Actor | Roles |
/// | :--- | :--- |
/// | `synthetic-ops-coordinator` | registry editor and viewer; Journal reader |
/// | `synthetic-ward-viewer` | registry viewer; Journal reader |
/// | `synthetic-unassigned` | none |
pub fn dev_actors() -> Vec<Actor> {
    let actor = |id: &str, roles: &[&str]| {
        Actor::development(id, ActorKind::Person, roles)
            .unwrap_or_else(|| panic!("invalid built-in development actor {id}"))
    };
    vec![
        actor(
            "synthetic-ops-coordinator",
            &[names::EDITOR, names::VIEWER, JOURNAL_READER],
        ),
        actor("synthetic-ward-viewer", &[names::VIEWER, JOURNAL_READER]),
        actor("synthetic-unassigned", &[]),
    ]
}

/// The node with the default profile configuration.
pub fn node_spec() -> NodeSpec {
    node_spec_with(HospitalOpsRegistry::new())
}

/// The node with a given registry configuration (tests use a short
/// reversibility window).
pub fn node_spec_with(registry: HospitalOpsRegistry) -> NodeSpec {
    NodeSpec {
        profiles: vec![Arc::new(registry)],
        dev_actors: dev_actors(),
    }
}
