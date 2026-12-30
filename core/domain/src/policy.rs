// Classification: SHARED_ENGINEERING
//! K3 Policy: the decision point (TPS §10.4).
//!
//! K3 evaluates every access as a decision over subject attributes, resource
//! labels, purpose, directives, lawful basis and context. This slice
//! evaluates only the actor's roles, the action, its action class and the
//! purpose of use; it has no patient directives or lawful-basis registry
//! because it handles no personal data. Decisions are permit or deny;
//! permit-with-obligations is not implemented.
//!
//! Rules come from the Core ([`core_rules`]) and from each operating
//! profile's default policies (TPS §13.1). [`DevRolePolicy`] evaluates them
//! as a development-only, deny-by-default table. It is not the policy engine
//! to be selected under DG-POL-01, and it refuses to exist outside
//! [`DeploymentEnvironment::Development`].

use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::DeploymentEnvironment;
use crate::engine::ActionClass;
use crate::identity::{Actor, DevAdapterError};

/// Purpose of use (TPS §10.4). Only the purpose this slice needs is listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Operations,
}

/// Whether an action writes (a command) or reads (a query).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionKind {
    Command,
    Query,
}

/// Core query: read the Journal head.
pub const JOURNAL_HEAD_READ: &str = "core.journal.head.read";
/// Core role: may read the Journal head.
pub const JOURNAL_READER: &str = "core.journal.reader";

/// A policy decision request.
#[derive(Debug, Clone, Copy)]
pub struct PolicyRequest<'a> {
    pub actor: &'a Actor,
    pub kind: ActionKind,
    /// Namespaced wire name of the command or query.
    pub action: &'a str,
    pub action_class: ActionClass,
    pub purpose: Purpose,
}

/// Identifies the policy that made a decision, for audit and provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PolicyRef {
    pub id: &'static str,
    pub version: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyDecision {
    Permit {
        policy: PolicyRef,
    },
    Deny {
        policy: PolicyRef,
        reason: DenyReason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DenyReason {
    #[error("no policy rule covers this action (deny by default)")]
    NoMatchingRule,
    #[error("the purpose of use is not permitted for this action")]
    PurposeNotPermitted,
    #[error("the action class exceeds what this rule permits")]
    ActionClassNotPermitted,
    #[error("the actor holds none of the roles this action requires")]
    MissingRole,
}

impl DenyReason {
    pub fn code(self) -> &'static str {
        match self {
            Self::NoMatchingRule => "policy.no_matching_rule",
            Self::PurposeNotPermitted => "policy.purpose_not_permitted",
            Self::ActionClassNotPermitted => "policy.action_class_not_permitted",
            Self::MissingRole => "policy.missing_role",
        }
    }
}

/// A policy decision point. Implementations must deny by default.
pub trait PolicyDecisionPoint: Send + Sync + fmt::Debug {
    fn decide(&self, request: &PolicyRequest<'_>) -> PolicyDecision;
}

/// One default-policy rule: who may perform an action, for which purposes,
/// up to which action class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyRule {
    pub kind: ActionKind,
    pub action: &'static str,
    pub any_of_roles: &'static [&'static str],
    pub purposes: &'static [Purpose],
    pub max_class: ActionClass,
}

/// The Core's own rules.
pub fn core_rules() -> Vec<PolicyRule> {
    vec![PolicyRule {
        kind: ActionKind::Query,
        action: JOURNAL_HEAD_READ,
        any_of_roles: &[JOURNAL_READER],
        purposes: &[Purpose::Operations],
        max_class: ActionClass::A0,
    }]
}

/// DEVELOPMENT ONLY. A static, deny-by-default rule table.
#[derive(Debug, Clone)]
pub struct DevRolePolicy {
    rules: Vec<PolicyRule>,
}

impl DevRolePolicy {
    pub const POLICY: PolicyRef = PolicyRef {
        id: "dev-role-policy",
        version: "0.2.0",
    };

    /// Refuses to construct outside development, or with two rules for the
    /// same action: fails closed.
    pub fn new(
        environment: DeploymentEnvironment,
        rules: Vec<PolicyRule>,
    ) -> Result<Self, DevAdapterError> {
        if !environment.is_development() {
            return Err(DevAdapterError::OutsideDevelopment(environment));
        }
        let mut seen = HashSet::new();
        for rule in &rules {
            if !seen.insert((rule.kind, rule.action)) {
                return Err(DevAdapterError::DuplicatePolicyRule(rule.action));
            }
        }
        Ok(Self { rules })
    }
}

impl PolicyDecisionPoint for DevRolePolicy {
    fn decide(&self, request: &PolicyRequest<'_>) -> PolicyDecision {
        let deny = |reason| PolicyDecision::Deny {
            policy: Self::POLICY,
            reason,
        };
        let Some(rule) = self
            .rules
            .iter()
            .find(|r| r.kind == request.kind && r.action == request.action)
        else {
            return deny(DenyReason::NoMatchingRule);
        };
        if !rule.purposes.contains(&request.purpose) {
            return deny(DenyReason::PurposeNotPermitted);
        }
        if request.action_class > rule.max_class {
            return deny(DenyReason::ActionClassNotPermitted);
        }
        if !rule
            .any_of_roles
            .iter()
            .any(|role| request.actor.has_role(role))
        {
            return deny(DenyReason::MissingRole);
        }
        PolicyDecision::Permit {
            policy: Self::POLICY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::ActorKind;

    const EDITOR: &str = "profile.test.registry.editor";
    const CREATE: &str = "profile.test.thing.create";

    fn rules() -> Vec<PolicyRule> {
        let mut rules = core_rules();
        rules.push(PolicyRule {
            kind: ActionKind::Command,
            action: CREATE,
            any_of_roles: &[EDITOR],
            purposes: &[Purpose::Operations],
            max_class: ActionClass::A1,
        });
        rules
    }

    fn policy() -> DevRolePolicy {
        DevRolePolicy::new(DeploymentEnvironment::Development, rules()).expect("policy")
    }

    fn actor(roles: &[&str]) -> Actor {
        Actor::development("synthetic-tester", ActorKind::Person, roles).expect("actor")
    }

    fn request<'a>(
        actor: &'a Actor,
        kind: ActionKind,
        action: &'a str,
        class: ActionClass,
    ) -> PolicyRequest<'a> {
        PolicyRequest {
            actor,
            kind,
            action,
            action_class: class,
            purpose: Purpose::Operations,
        }
    }

    #[test]
    fn refuses_to_construct_outside_development_or_with_duplicate_rules() {
        assert!(DevRolePolicy::new(DeploymentEnvironment::Production, rules()).is_err());
        let mut twice = rules();
        twice.push(twice[0]);
        assert_eq!(
            DevRolePolicy::new(DeploymentEnvironment::Development, twice)
                .expect_err("expected an error"),
            DevAdapterError::DuplicatePolicyRule(JOURNAL_HEAD_READ)
        );
    }

    #[test]
    fn permits_only_matching_roles() {
        let policy = policy();
        let editor = actor(&[EDITOR]);
        let nobody = actor(&[]);
        assert!(matches!(
            policy.decide(&request(
                &editor,
                ActionKind::Command,
                CREATE,
                ActionClass::A1
            )),
            PolicyDecision::Permit { .. }
        ));
        assert!(matches!(
            policy.decide(&request(
                &nobody,
                ActionKind::Command,
                CREATE,
                ActionClass::A1
            )),
            PolicyDecision::Deny {
                reason: DenyReason::MissingRole,
                ..
            }
        ));
        let reader = actor(&[JOURNAL_READER]);
        assert!(matches!(
            policy.decide(&request(
                &reader,
                ActionKind::Query,
                JOURNAL_HEAD_READ,
                ActionClass::A0
            )),
            PolicyDecision::Permit { .. }
        ));
    }

    #[test]
    fn denies_escalated_classes_and_kind_mismatches() {
        let policy = policy();
        let editor = actor(&[EDITOR]);
        assert!(matches!(
            policy.decide(&request(
                &editor,
                ActionKind::Command,
                CREATE,
                ActionClass::A2
            )),
            PolicyDecision::Deny {
                reason: DenyReason::ActionClassNotPermitted,
                ..
            }
        ));
        // A rule for a command does not authorise a query of the same name.
        assert!(matches!(
            policy.decide(&request(
                &editor,
                ActionKind::Query,
                CREATE,
                ActionClass::A0
            )),
            PolicyDecision::Deny {
                reason: DenyReason::NoMatchingRule,
                ..
            }
        ));
    }

    #[test]
    fn denies_by_default_when_no_rule_matches() {
        let policy =
            DevRolePolicy::new(DeploymentEnvironment::Development, vec![]).expect("policy");
        let editor = actor(&[EDITOR, JOURNAL_READER]);
        assert!(matches!(
            policy.decide(&request(
                &editor,
                ActionKind::Query,
                JOURNAL_HEAD_READ,
                ActionClass::A0
            )),
            PolicyDecision::Deny {
                reason: DenyReason::NoMatchingRule,
                ..
            }
        ));
    }
}
