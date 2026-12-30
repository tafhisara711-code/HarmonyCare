// Classification: SHARED_ENGINEERING
//! harmonyCare Core domain logic (PDR-0003, as amended by PDR-0004; both Proposed).
//!
//! This crate is pure: it performs no I/O, has no transport or persistence
//! dependencies, and reads no clock or random source. Callers supply time and
//! identifiers, so every decision is deterministic and replayable (TPS §9.5).
//!
//! It holds only what every institution shares (TPS §5.1 P1). Profile
//! concepts, such as the hospital's operational resource registry, live in
//! profile crates under `profiles/` (TPS §13.1).
//!
//! | Module | TPS service | What it contains |
//! | :--- | :--- | :--- |
//! | [`journal`] | K1 Institutional Journal | Event record, semantic schema versions, canonical encoding, hash chain, legacy upcast (§5.2, §7.3 R4, §21.1) |
//! | [`policy`] | K3 Policy, Consent and Audit | Deny-by-default decision point; development-only rule table (§10.4) |
//! | [`identity`] | K4 Identity and Registries | Actors and roles; a development-only identification adapter (§10.2) |
//! | [`engine`] | K5 Execution Engine | Action classes, approval gate, command specifications and reversibility (§9.3, §9.4) |
//! | [`naming`] | (all) | Namespaced wire names (§7.3 R3) |
//!
//! Status: development-only code running on synthetic data. Nothing in this
//! crate is a production identity provider, a policy engine selected under
//! DG-POL-01, or a compliant security control. Build state in the Evidence
//! Register changes only through the founder.

pub mod engine;
pub mod identity;
pub mod journal;
pub mod naming;
pub mod policy;

mod environment;

pub use environment::{DeploymentEnvironment, EnvironmentError};
