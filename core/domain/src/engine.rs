// Classification: SHARED_ENGINEERING
//! K5 Execution Engine: action classes, the approval gate, command
//! specifications and their reversibility (TPS §9.1, §9.3, §9.4).
//!
//! The Core knows no concrete command. Operating profiles declare theirs as
//! [`CommandSpec`]s (TPS §13.1: a profile brings its internal workflows on K5).
//! Every command carries a client-generated identifier that is its
//! idempotency key, so retrying it cannot produce a second effect (§9.4,
//! §21.1). The action class decides whether a command may run under policy
//! alone or needs a human approval first (§9.3). This slice records no
//! approvals (WP-06 is not built), so every class that needs one is refused.
//!
//! Reversibility (§9.3): an A1 or A3 action may run under policy only if it
//! belongs to the institution's reversible set, that is, if a compensating
//! action can undo it within a stated window. [`validate_catalogue`] refuses,
//! at startup, any A1 or A3 command that does not declare its compensation.

use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::identity::ActorId;
use crate::journal::canonical_json_bytes;
use crate::naming::{NameError, namespace_of};

/// Action classes A0 to A5 (TPS §9.3), ordered by required authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub enum ActionClass {
    /// Informational: displays or notifies only.
    A0,
    /// Operational, reversible, no effect on care.
    A1,
    /// Operational, affecting the timing, place or sequence of care.
    A2,
    /// Clinical-preparatory.
    A3,
    /// Clinical-decisive.
    A4,
    /// Emergency override (break-glass).
    A5,
}

impl ActionClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::A0 => "A0",
            Self::A1 => "A1",
            Self::A2 => "A2",
            Self::A3 => "A3",
            Self::A4 => "A4",
            Self::A5 => "A5",
        }
    }

    /// Whether execution needs a human approval or initiation event, beyond
    /// a policy permit. A3 counts as needing one because it is cancelled
    /// unless approved within its window (§9.3).
    pub fn requires_human_approval(self) -> bool {
        !matches!(self, Self::A0 | Self::A1)
    }

    /// Whether policy-only execution also requires a declared compensating
    /// action and reversibility window (§9.3: A1 and A3).
    pub fn requires_reversal(self) -> bool {
        matches!(self, Self::A1 | Self::A3)
    }
}

impl fmt::Display for ActionClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The approval gate. Classes that need a human approval cannot execute in
/// this slice, because approval events (§9.3) are not implemented.
pub fn approval_gate(class: ActionClass) -> Result<(), Rejection> {
    if class.requires_human_approval() {
        Err(Rejection::ApprovalUnavailable { class })
    } else {
        Ok(())
    }
}

/// How an action is undone: the compensating command and the window,
/// measured from the action's record time, within which it may be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reversal {
    pub compensated_by: &'static str,
    pub window: Duration,
}

/// A command a profile offers, with its action class and reversibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommandSpec {
    /// Namespaced wire name (TPS §7.3 R3).
    pub name: &'static str,
    pub action_class: ActionClass,
    pub reversal: Option<Reversal>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogueError {
    #[error(transparent)]
    InvalidName(#[from] NameError),
    #[error("command {0} is declared twice")]
    Duplicate(&'static str),
    #[error("command {name} is {class} but declares no compensating action (TPS §9.3)")]
    MissingReversal {
        name: &'static str,
        class: ActionClass,
    },
    #[error(
        "command {name} names compensating command {compensated_by}, which is not in the catalogue"
    )]
    UnknownCompensation {
        name: &'static str,
        compensated_by: &'static str,
    },
    #[error("command {0} declares an empty reversibility window")]
    EmptyWindow(&'static str),
}

/// Checks a command catalogue before the engine accepts it: namespaced,
/// unique names, and a declared, resolvable compensation for every class
/// that needs one.
pub fn validate_catalogue(specs: &[CommandSpec]) -> Result<(), CatalogueError> {
    let mut seen: HashMap<&str, &CommandSpec> = HashMap::new();
    for spec in specs {
        namespace_of(spec.name)?;
        if seen.insert(spec.name, spec).is_some() {
            return Err(CatalogueError::Duplicate(spec.name));
        }
    }
    for spec in specs {
        match spec.reversal {
            None if spec.action_class.requires_reversal() => {
                return Err(CatalogueError::MissingReversal {
                    name: spec.name,
                    class: spec.action_class,
                });
            }
            Some(r) if !seen.contains_key(r.compensated_by) => {
                return Err(CatalogueError::UnknownCompensation {
                    name: spec.name,
                    compensated_by: r.compensated_by,
                });
            }
            Some(r) if r.window.is_zero() => return Err(CatalogueError::EmptyWindow(spec.name)),
            _ => {}
        }
    }
    Ok(())
}

/// The client-generated command identifier and idempotency key. The nil UUID
/// is refused because it is a common placeholder value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct CommandId(Uuid);

impl CommandId {
    pub fn new(id: Uuid) -> Result<Self, Rejection> {
        if id.is_nil() {
            return Err(Rejection::Invalid {
                code: "command.invalid_command_id",
                detail: "command_id must be a non-nil UUID generated by the client".to_owned(),
            });
        }
        Ok(Self(id))
    }

    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl fmt::Display for CommandId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A fingerprint of who asked for what, so that a reused command identifier
/// with different content is detected instead of silently replayed.
pub fn request_fingerprint(actor: &ActorId, command_name: &str, body: &Value) -> [u8; 32] {
    let material = serde_json::json!({
        "actor_id": actor.as_str(),
        "body": body,
        "type": command_name,
    });
    Sha256::digest(canonical_json_bytes(&material)).into()
}

/// Why the engine refused a command. None of these change state.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Rejection {
    #[error("{code}: {detail}")]
    Invalid { code: &'static str, detail: String },
    #[error("{code}: {detail}")]
    PreconditionFailed { code: &'static str, detail: String },
    #[error(
        "action class {class} requires a human approval, which this development slice cannot record"
    )]
    ApprovalUnavailable { class: ActionClass },
}

impl Rejection {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid { code, .. } | Self::PreconditionFailed { code, .. } => code,
            Self::ApprovalUnavailable { .. } => "engine.approval_unavailable",
        }
    }

    pub fn invalid(code: &'static str, detail: impl Into<String>) -> Self {
        Self::Invalid {
            code,
            detail: detail.into(),
        }
    }

    pub fn precondition(code: &'static str, detail: impl Into<String>) -> Self {
        Self::PreconditionFailed {
            code,
            detail: detail.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Duration = Duration::from_secs(86_400);

    fn spec(name: &'static str, class: ActionClass, reversal: Option<Reversal>) -> CommandSpec {
        CommandSpec {
            name,
            action_class: class,
            reversal,
        }
    }

    #[test]
    fn only_a0_and_a1_pass_the_approval_gate() {
        assert_eq!(approval_gate(ActionClass::A0), Ok(()));
        assert_eq!(approval_gate(ActionClass::A1), Ok(()));
        for class in [
            ActionClass::A2,
            ActionClass::A3,
            ActionClass::A4,
            ActionClass::A5,
        ] {
            assert_eq!(
                approval_gate(class),
                Err(Rejection::ApprovalUnavailable { class }),
                "{class}"
            );
        }
    }

    #[test]
    fn a_reversible_pair_is_a_valid_catalogue() {
        let undo = Reversal {
            compensated_by: "profile.test.thing.retract",
            window: DAY,
        };
        let redo = Reversal {
            compensated_by: "profile.test.thing.create",
            window: DAY,
        };
        let catalogue = [
            spec("profile.test.thing.create", ActionClass::A1, Some(undo)),
            spec("profile.test.thing.retract", ActionClass::A1, Some(redo)),
            spec("profile.test.thing.notify", ActionClass::A0, None),
        ];
        assert_eq!(validate_catalogue(&catalogue), Ok(()));
    }

    #[test]
    fn a1_without_compensation_is_refused() {
        let catalogue = [spec("profile.test.thing.create", ActionClass::A1, None)];
        assert!(matches!(
            validate_catalogue(&catalogue),
            Err(CatalogueError::MissingReversal { .. })
        ));
    }

    #[test]
    fn catalogue_errors_are_detected() {
        let dangling = Reversal {
            compensated_by: "profile.test.thing.missing",
            window: DAY,
        };
        assert!(matches!(
            validate_catalogue(&[spec("profile.test.a.b", ActionClass::A1, Some(dangling))]),
            Err(CatalogueError::UnknownCompensation { .. })
        ));
        let empty = Reversal {
            compensated_by: "profile.test.a.b",
            window: Duration::ZERO,
        };
        assert!(matches!(
            validate_catalogue(&[spec("profile.test.a.b", ActionClass::A1, Some(empty))]),
            Err(CatalogueError::EmptyWindow(_))
        ));
        assert!(matches!(
            validate_catalogue(&[spec("ops.resource.register", ActionClass::A0, None)]),
            Err(CatalogueError::InvalidName(_))
        ));
        let twice = [
            spec("core.test.x", ActionClass::A0, None),
            spec("core.test.x", ActionClass::A0, None),
        ];
        assert_eq!(
            validate_catalogue(&twice),
            Err(CatalogueError::Duplicate("core.test.x"))
        );
    }

    #[test]
    fn nil_command_id_is_refused() {
        assert_eq!(
            CommandId::new(Uuid::nil())
                .expect_err("expected an error")
                .code(),
            "command.invalid_command_id"
        );
    }

    #[test]
    fn fingerprint_ignores_key_order_but_not_content_or_actor() {
        let alice = ActorId::parse("synthetic-a").expect("id");
        let bob = ActorId::parse("synthetic-b").expect("id");
        let t = "profile.test.thing.create";
        let a: Value = serde_json::from_str(r#"{"x":1,"y":{"b":2,"a":1}}"#).expect("json");
        let b: Value = serde_json::from_str(r#"{"y":{"a":1,"b":2},"x":1}"#).expect("json");
        let c: Value = serde_json::from_str(r#"{"x":2,"y":{"a":1,"b":2}}"#).expect("json");
        assert_eq!(
            request_fingerprint(&alice, t, &a),
            request_fingerprint(&alice, t, &b)
        );
        assert_ne!(
            request_fingerprint(&alice, t, &a),
            request_fingerprint(&alice, t, &c)
        );
        assert_ne!(
            request_fingerprint(&alice, t, &a),
            request_fingerprint(&bob, t, &a)
        );
    }
}
