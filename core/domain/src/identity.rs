// Classification: SHARED_ENGINEERING
//! K4 Identity and Registries: the actor model (TPS §10.2).
//!
//! Every request is made by an [`Actor`]. Interfaces are actor-aware (NN10):
//! the actor's kind, roles and assurance level travel with every command and
//! are written into Journal provenance. Roles are namespaced names (TPS §7.3
//! R3); profiles define their own role catalogue (TPS §13.1).
//!
//! The only [`Authenticator`] is [`DevIdentityAdapter`], a development-only
//! stand-in for NovaCard workforce authentication. It checks no secret, so it
//! identifies; it does not authenticate. It refuses to exist outside
//! [`DeploymentEnvironment::Development`] and accepts only visibly synthetic
//! actors.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::DeploymentEnvironment;
use crate::naming::namespace_of;

/// A stable, local actor identifier: 3 to 64 characters of `a-z`, `0-9` and `-`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct ActorId(String);

impl ActorId {
    pub fn parse(value: &str) -> Option<Self> {
        let valid_len = (3..=64).contains(&value.len());
        let valid_chars = value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        (valid_len && valid_chars).then(|| Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ActorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether an actor is a person or a workload (TPS §31.2 distinguishes them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    Person,
    Workload,
}

/// How strongly the actor's identity was established.
///
/// TPS §10.2 defines AL1 to AL5. No mechanism in this slice reaches AL1, so
/// the only level is an explicitly unverified development level. It is
/// recorded in provenance so that development events can never be mistaken
/// for events made under real workforce authentication.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssuranceLevel {
    DevelopmentUnverified,
}

/// A namespaced role name, for example `core.journal.reader`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct Role(String);

impl Role {
    pub fn parse(name: &str) -> Option<Self> {
        namespace_of(name).ok().map(|_| Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The actor on whose behalf a request is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub id: ActorId,
    pub kind: ActorKind,
    pub assurance: AssuranceLevel,
    pub roles: Vec<Role>,
}

impl Actor {
    pub fn has_role(&self, role: &str) -> bool {
        self.roles.iter().any(|r| r.as_str() == role)
    }

    /// A development actor with the unverified development assurance level.
    /// Returns `None` if the id or any role name is invalid.
    pub fn development(id: &str, kind: ActorKind, roles: &[&str]) -> Option<Self> {
        Some(Self {
            id: ActorId::parse(id)?,
            kind,
            assurance: AssuranceLevel::DevelopmentUnverified,
            roles: roles
                .iter()
                .map(|r| Role::parse(r))
                .collect::<Option<Vec<_>>>()?,
        })
    }
}

/// Establishes the actor behind a request from the credential it presented.
pub trait Authenticator: Send + Sync + fmt::Debug {
    /// `credential` is the bearer credential, if any. Implementations must
    /// fail closed: anything they cannot positively identify is an error.
    fn authenticate(&self, credential: Option<&str>) -> Result<Actor, AuthenticationError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AuthenticationError {
    #[error("no credential was presented")]
    MissingCredential,
    #[error("the credential is malformed")]
    MalformedCredential,
    #[error("the credential does not identify a known actor")]
    UnknownActor,
}

impl AuthenticationError {
    pub fn code(self) -> &'static str {
        match self {
            Self::MissingCredential => "auth.missing_credential",
            Self::MalformedCredential => "auth.malformed_credential",
            Self::UnknownActor => "auth.unknown_actor",
        }
    }
}

/// Why a development-only adapter refused to start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DevAdapterError {
    #[error(
        "development-only identity and policy adapters refuse to run in the {0} environment; \
         no production identity provider (K4, NovaCard) or policy engine (K3, DG-POL-01) exists yet"
    )]
    OutsideDevelopment(DeploymentEnvironment),
    #[error(
        "development actor {0:?} must be visibly synthetic: its id must start with \"synthetic-\""
    )]
    NonSyntheticActor(String),
    #[error("development actor {0:?} is listed twice")]
    DuplicateActor(String),
    #[error("policy rule for {0} is declared twice")]
    DuplicatePolicyRule(&'static str),
}

/// DEVELOPMENT ONLY. Identifies one actor from a fixed synthetic directory
/// from a credential of the form `dev-actor:<actor-id>`.
///
/// No secret is checked, so anyone who can reach the service can claim any
/// synthetic actor. This is acceptable only because the service runs on a
/// loopback address with synthetic data. It is not a security control.
#[derive(Debug)]
pub struct DevIdentityAdapter {
    directory: Vec<Actor>,
}

impl DevIdentityAdapter {
    pub const CREDENTIAL_PREFIX: &'static str = "dev-actor:";
    pub const SYNTHETIC_PREFIX: &'static str = "synthetic-";

    /// Refuses to construct outside development, and refuses any actor that
    /// is not visibly synthetic (OD-011): fails closed.
    pub fn new(
        environment: DeploymentEnvironment,
        directory: Vec<Actor>,
    ) -> Result<Self, DevAdapterError> {
        if !environment.is_development() {
            return Err(DevAdapterError::OutsideDevelopment(environment));
        }
        let mut seen = std::collections::HashSet::new();
        for actor in &directory {
            if !actor.id.as_str().starts_with(Self::SYNTHETIC_PREFIX) {
                return Err(DevAdapterError::NonSyntheticActor(actor.id.to_string()));
            }
            if !seen.insert(actor.id.clone()) {
                return Err(DevAdapterError::DuplicateActor(actor.id.to_string()));
            }
        }
        Ok(Self { directory })
    }

    pub fn actors(&self) -> &[Actor] {
        &self.directory
    }
}

impl Authenticator for DevIdentityAdapter {
    fn authenticate(&self, credential: Option<&str>) -> Result<Actor, AuthenticationError> {
        let credential = credential.ok_or(AuthenticationError::MissingCredential)?;
        let actor_id = credential
            .strip_prefix(Self::CREDENTIAL_PREFIX)
            .and_then(ActorId::parse)
            .ok_or(AuthenticationError::MalformedCredential)?;
        self.directory
            .iter()
            .find(|actor| actor.id == actor_id)
            .cloned()
            .ok_or(AuthenticationError::UnknownActor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory() -> Vec<Actor> {
        vec![
            Actor::development(
                "synthetic-editor",
                ActorKind::Person,
                &["profile.test.registry.editor", "core.journal.reader"],
            )
            .expect("actor"),
            Actor::development("synthetic-nobody-assigned", ActorKind::Person, &[]).expect("actor"),
        ]
    }

    fn adapter() -> DevIdentityAdapter {
        DevIdentityAdapter::new(DeploymentEnvironment::Development, directory()).expect("adapter")
    }

    #[test]
    fn refuses_to_construct_outside_development() {
        assert_eq!(
            DevIdentityAdapter::new(DeploymentEnvironment::Production, directory())
                .expect_err("expected an error"),
            DevAdapterError::OutsideDevelopment(DeploymentEnvironment::Production)
        );
    }

    #[test]
    fn refuses_actors_that_are_not_visibly_synthetic_or_duplicated() {
        let real_looking = Actor::development("dr-jones", ActorKind::Person, &[]).expect("actor");
        assert!(matches!(
            DevIdentityAdapter::new(DeploymentEnvironment::Development, vec![real_looking]),
            Err(DevAdapterError::NonSyntheticActor(_))
        ));
        let mut twice = directory();
        twice.push(twice[0].clone());
        assert!(matches!(
            DevIdentityAdapter::new(DeploymentEnvironment::Development, twice),
            Err(DevAdapterError::DuplicateActor(_))
        ));
    }

    #[test]
    fn roles_must_be_namespaced() {
        assert!(Actor::development("synthetic-x", ActorKind::Person, &["editor"]).is_none());
        assert!(Role::parse("core.journal.reader").is_some());
    }

    #[test]
    fn identifies_known_synthetic_actors() {
        let actor = adapter()
            .authenticate(Some("dev-actor:synthetic-editor"))
            .expect("known actor");
        assert_eq!(actor.id.as_str(), "synthetic-editor");
        assert!(actor.has_role("profile.test.registry.editor"));
        assert_eq!(actor.assurance, AssuranceLevel::DevelopmentUnverified);
    }

    #[test]
    fn fails_closed_on_missing_malformed_or_unknown_credentials() {
        let adapter = adapter();
        assert_eq!(
            adapter.authenticate(None),
            Err(AuthenticationError::MissingCredential)
        );
        for malformed in [
            "",
            "synthetic-editor",
            "dev-actor:",
            "dev-actor:UPPER",
            "dev-actor:a b",
        ] {
            assert_eq!(
                adapter.authenticate(Some(malformed)),
                Err(AuthenticationError::MalformedCredential),
                "{malformed:?}"
            );
        }
        assert_eq!(
            adapter.authenticate(Some("dev-actor:synthetic-nobody")),
            Err(AuthenticationError::UnknownActor)
        );
    }
}
