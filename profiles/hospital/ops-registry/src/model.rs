// Classification: SHARED_ENGINEERING
//! Pure domain model of the hospital operational resource registry (NovaOps
//! ops-registry, TPS §14.3; RESOURCE is a Core class, §7.2, and the room,
//! bed-space and equipment kinds are hospital-profile extensions, §7.4).
//!
//! Registering a resource is action class A1 (§9.3): it is operational and
//! does not alter when, where or in what order anyone receives care. A1
//! requires a declared compensation (§9.3): a registration can be retracted
//! within the reversibility window, after which the local identifier is free
//! again, so retraction after registration leaves the registry as it was.
//! Retraction is itself A1, compensated by registering again.
//!
//! Every type here is PROVISIONAL and platform-internal (PDR-0003, PDR-0004).

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use chrono::{DateTime, Utc};
use harmonycare_domain::engine::Rejection;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The kinds of resource the registry holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceKind {
    OperatingRoom,
    BedSpace,
    Equipment,
}

impl ResourceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OperatingRoom => "operating_room",
            Self::BedSpace => "bed_space",
            Self::Equipment => "equipment",
        }
    }
}

/// The institution's own identifier for a resource, under a namespace
/// (TPS §7.3 R3 and R10). R10's assurance component is not modelled yet.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalIdentifier {
    pub namespace: String,
    pub value: String,
}

impl fmt::Display for LocalIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}|{}", self.namespace, self.value)
    }
}

/// The Core's identifier for a registered resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ResourceId(pub Uuid);

impl fmt::Display for ResourceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

pub fn subject_of(id: ResourceId) -> String {
    format!("profile.hospital.ops.resource/{id}")
}

pub const NAMESPACE_MAX_LEN: usize = 64;
pub const LOCAL_VALUE_MAX_LEN: usize = 64;
pub const DISPLAY_NAME_MAX_LEN: usize = 120;

/// Command body of `profile.hospital.ops.resource.register` (schema 1.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterResource {
    pub kind: ResourceKind,
    pub local_id: LocalIdentifier,
    pub display_name: String,
}

impl RegisterResource {
    /// Stateless validation. Runs before any state is read.
    pub fn validate(&self) -> Result<(), Rejection> {
        let ns = &self.local_id.namespace;
        if ns.is_empty()
            || ns.len() > NAMESPACE_MAX_LEN
            || !ns
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        {
            return Err(Rejection::invalid(
                "command.invalid_local_id_namespace",
                format!(
                    "local_id.namespace must be 1 to {NAMESPACE_MAX_LEN} characters of a-z, 0-9, '.' or '-'"
                ),
            ));
        }
        let value = &self.local_id.value;
        if value.is_empty()
            || value.len() > LOCAL_VALUE_MAX_LEN
            || !value.bytes().all(|b| b.is_ascii_graphic())
        {
            return Err(Rejection::invalid(
                "command.invalid_local_id_value",
                format!(
                    "local_id.value must be 1 to {LOCAL_VALUE_MAX_LEN} printable ASCII characters without spaces"
                ),
            ));
        }
        let name = &self.display_name;
        let chars = name.chars().count();
        if name.trim() != name
            || chars == 0
            || chars > DISPLAY_NAME_MAX_LEN
            || name.chars().any(char::is_control)
        {
            return Err(Rejection::invalid(
                "command.invalid_display_name",
                format!(
                    "display_name must be 1 to {DISPLAY_NAME_MAX_LEN} characters, without control \
                     characters or leading or trailing whitespace"
                ),
            ));
        }
        Ok(())
    }

    /// Decides against current state (TPS §21.1: accept iff the
    /// preconditions hold and the resulting state satisfies every invariant).
    /// `local_id_in_use` must be read under the Journal head lock.
    pub fn decide(
        &self,
        local_id_in_use: bool,
        resource_id: ResourceId,
    ) -> Result<ResourceRegistered, Rejection> {
        if local_id_in_use {
            return Err(Rejection::precondition(
                "precondition.local_id_in_use",
                format!(
                    "an active resource with local_id {} is already registered",
                    self.local_id
                ),
            ));
        }
        Ok(ResourceRegistered {
            resource_id,
            kind: self.kind,
            local_id: self.local_id.clone(),
            display_name: self.display_name.clone(),
        })
    }
}

/// Why a registration is retracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetractionReason {
    EnteredInError,
    DuplicateRegistration,
}

impl RetractionReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnteredInError => "entered_in_error",
            Self::DuplicateRegistration => "duplicate_registration",
        }
    }
}

/// Command body of `profile.hospital.ops.resource.retract` (schema 1.0): the
/// compensating action for a registration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetractRegistration {
    pub resource_id: ResourceId,
    pub reason: RetractionReason,
}

/// Registry lifecycle of a resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceStatus {
    Active,
    Retracted,
}

/// What a retraction needs to know about the registration it undoes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistrationFacts {
    pub status: ResourceStatus,
    /// Record time of the registration.
    pub registered_at: DateTime<Utc>,
    pub registration_sequence: u64,
}

impl RetractRegistration {
    /// Decides the compensation: the registration must exist, be active, and
    /// still be inside its reversibility window, measured from its record
    /// time. The window is half-open: `[registered_at, registered_at + window)`.
    pub fn decide(
        &self,
        registration: Option<RegistrationFacts>,
        now: DateTime<Utc>,
        window: Duration,
    ) -> Result<ResourceRetracted, Rejection> {
        let Some(facts) = registration else {
            return Err(Rejection::precondition(
                "precondition.resource_not_found",
                format!("no resource {} is registered", self.resource_id),
            ));
        };
        if facts.status != ResourceStatus::Active {
            return Err(Rejection::precondition(
                "precondition.resource_not_active",
                format!("resource {} is already retracted", self.resource_id),
            ));
        }
        let window = chrono::Duration::from_std(window).unwrap_or(chrono::Duration::MAX);
        let closes = facts
            .registered_at
            .checked_add_signed(window)
            .unwrap_or(DateTime::<Utc>::MAX_UTC);
        if now >= closes || now < facts.registered_at {
            return Err(Rejection::precondition(
                "precondition.reversal_window_closed",
                format!(
                    "the registration of resource {} can no longer be retracted: its reversibility \
                     window closed at {}",
                    self.resource_id,
                    closes.to_rfc3339()
                ),
            ));
        }
        Ok(ResourceRetracted {
            resource_id: self.resource_id,
            reason: self.reason,
            registration_sequence: facts.registration_sequence,
        })
    }
}

/// Event payload of `profile.hospital.ops.resource.registered` (schema 1.0).
/// Slice-1 events of type `ops.resource.registered` (legacy envelope) have
/// the same payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceRegistered {
    pub resource_id: ResourceId,
    pub kind: ResourceKind,
    pub local_id: LocalIdentifier,
    pub display_name: String,
}

/// Event payload of `profile.hospital.ops.resource.retracted` (schema 1.0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceRetracted {
    pub resource_id: ResourceId,
    pub reason: RetractionReason,
    /// Journal sequence of the registration this event undoes (R8).
    pub registration_sequence: u64,
}

/// An in-memory fold of registry events: `S_n = apply(S_{n-1}, e_n)` (TPS §21.1).
/// The PostgreSQL projection is the serving read model; this fold is the
/// executable specification it is tested against.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryState {
    resources: BTreeMap<ResourceId, (ResourceRegistered, ResourceStatus)>,
    active_by_local_id: BTreeMap<LocalIdentifier, ResourceId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InvariantViolation {
    #[error("resource {0} is registered twice")]
    DuplicateResourceId(ResourceId),
    #[error("local_id {0} is assigned to two active resources")]
    DuplicateLocalId(LocalIdentifier),
    #[error("resource {0} cannot be retracted: unknown or not active")]
    NotActive(ResourceId),
}

impl RegistryState {
    pub fn local_id_in_use(&self, local_id: &LocalIdentifier) -> bool {
        self.active_by_local_id.contains_key(local_id)
    }

    pub fn status(&self, id: ResourceId) -> Option<ResourceStatus> {
        self.resources.get(&id).map(|(_, s)| *s)
    }

    pub fn len(&self) -> usize {
        self.resources.len()
    }

    pub fn is_empty(&self) -> bool {
        self.resources.is_empty()
    }

    pub fn active_count(&self) -> usize {
        self.active_by_local_id.len()
    }

    pub fn resources(&self) -> impl Iterator<Item = (&ResourceRegistered, ResourceStatus)> {
        self.resources.values().map(|(r, s)| (r, *s))
    }

    /// Applies a registration. One that would break an invariant is refused
    /// and leaves the state unchanged.
    pub fn apply_registered(
        &mut self,
        event: &ResourceRegistered,
    ) -> Result<(), InvariantViolation> {
        if self.resources.contains_key(&event.resource_id) {
            return Err(InvariantViolation::DuplicateResourceId(event.resource_id));
        }
        if self.active_by_local_id.contains_key(&event.local_id) {
            return Err(InvariantViolation::DuplicateLocalId(event.local_id.clone()));
        }
        self.active_by_local_id
            .insert(event.local_id.clone(), event.resource_id);
        self.resources
            .insert(event.resource_id, (event.clone(), ResourceStatus::Active));
        Ok(())
    }

    /// Applies a retraction: the resource becomes retracted and its local
    /// identifier is free again.
    pub fn apply_retracted(&mut self, event: &ResourceRetracted) -> Result<(), InvariantViolation> {
        let Some((registered, status)) = self.resources.get_mut(&event.resource_id) else {
            return Err(InvariantViolation::NotActive(event.resource_id));
        };
        if *status != ResourceStatus::Active {
            return Err(InvariantViolation::NotActive(event.resource_id));
        }
        *status = ResourceStatus::Retracted;
        self.active_by_local_id.remove(&registered.local_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use proptest::prelude::*;

    const DAY: Duration = Duration::from_secs(86_400);

    fn command(ns: &str, value: &str, name: &str) -> RegisterResource {
        RegisterResource {
            kind: ResourceKind::OperatingRoom,
            local_id: LocalIdentifier {
                namespace: ns.to_owned(),
                value: value.to_owned(),
            },
            display_name: name.to_owned(),
        }
    }

    fn t(secs: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(1_800_000_000 + secs, 0)
            .single()
            .expect("time")
    }

    fn facts(status: ResourceStatus) -> Option<RegistrationFacts> {
        Some(RegistrationFacts {
            status,
            registered_at: t(0),
            registration_sequence: 7,
        })
    }

    #[test]
    fn accepts_a_well_formed_registration() {
        assert_eq!(
            command(
                "synthetic.example.org",
                "OR-01",
                "Synthetic Operating Room 1"
            )
            .validate(),
            Ok(())
        );
    }

    #[test]
    fn rejects_malformed_fields() {
        let cases = [
            (
                command("", "OR-01", "Room"),
                "command.invalid_local_id_namespace",
            ),
            (
                command("Upper.Case", "OR-01", "Room"),
                "command.invalid_local_id_namespace",
            ),
            (command("ns", "", "Room"), "command.invalid_local_id_value"),
            (
                command("ns", "OR 01", "Room"),
                "command.invalid_local_id_value",
            ),
            (command("ns", "OR-01", ""), "command.invalid_display_name"),
            (
                command("ns", "OR-01", " Room"),
                "command.invalid_display_name",
            ),
            (
                command("ns", "OR-01", "Room\u{7}"),
                "command.invalid_display_name",
            ),
            (
                command("ns", "OR-01", &"x".repeat(DISPLAY_NAME_MAX_LEN + 1)),
                "command.invalid_display_name",
            ),
        ];
        for (cmd, code) in cases {
            assert_eq!(
                cmd.validate().expect_err("expected an error").code(),
                code,
                "{cmd:?}"
            );
        }
    }

    #[test]
    fn registration_refuses_an_active_local_id() {
        let err = command("ns", "OR-01", "Room")
            .decide(true, ResourceId(Uuid::nil()))
            .expect_err("expected an error");
        assert_eq!(err.code(), "precondition.local_id_in_use");
    }

    #[test]
    fn retraction_is_allowed_only_inside_its_half_open_window() {
        let retract = RetractRegistration {
            resource_id: ResourceId(Uuid::from_u128(1)),
            reason: RetractionReason::EnteredInError,
        };
        let ok = retract
            .decide(facts(ResourceStatus::Active), t(86_399), DAY)
            .expect("inside the window");
        assert_eq!(ok.registration_sequence, 7);
        let code =
            |r: Result<ResourceRetracted, Rejection>| r.expect_err("expected an error").code();
        assert_eq!(
            code(retract.decide(facts(ResourceStatus::Active), t(86_400), DAY)),
            "precondition.reversal_window_closed"
        );
        assert_eq!(
            code(retract.decide(facts(ResourceStatus::Active), t(-1), DAY)),
            "precondition.reversal_window_closed",
            "a clock that went backwards fails closed"
        );
        assert_eq!(
            code(retract.decide(facts(ResourceStatus::Retracted), t(1), DAY)),
            "precondition.resource_not_active"
        );
        assert_eq!(
            code(retract.decide(None, t(1), DAY)),
            "precondition.resource_not_found"
        );
    }

    #[test]
    fn retraction_undoes_registration() {
        let mut state = RegistryState::default();
        let before = state.clone();
        let registered = command("ns", "OR-01", "Room")
            .decide(false, ResourceId(Uuid::from_u128(1)))
            .expect("accepted");
        state.apply_registered(&registered).expect("register");
        state
            .apply_retracted(&ResourceRetracted {
                resource_id: registered.resource_id,
                reason: RetractionReason::EnteredInError,
                registration_sequence: 1,
            })
            .expect("retract");
        // The compensation restores the registry's observable state: no
        // active resource, and the local identifier is free again.
        assert_eq!(state.active_count(), before.active_count());
        assert!(!state.local_id_in_use(&registered.local_id));
        assert_eq!(
            state.status(registered.resource_id),
            Some(ResourceStatus::Retracted)
        );
    }

    #[derive(Debug, Clone)]
    enum Op {
        Register(u8),
        Retract(usize),
    }

    fn op() -> impl Strategy<Value = Op> {
        prop_oneof![
            (0u8..8).prop_map(Op::Register),
            (0usize..40).prop_map(Op::Retract)
        ]
    }

    proptest! {
        /// For any sequence of registrations and retractions decided against
        /// the folded state, applying what is accepted never breaks an
        /// invariant: at most one active resource per local identifier, and
        /// only active resources can be retracted.
        #[test]
        fn fold_preserves_invariants(ops in proptest::collection::vec(op(), 0..80)) {
            let mut state = RegistryState::default();
            let mut ids: Vec<ResourceId> = Vec::new();
            for (i, op) in ops.iter().enumerate() {
                match op {
                    Op::Register(v) => {
                        let cmd = command("synthetic.example.org", &format!("R-{v}"), "Synthetic resource");
                        let in_use = state.local_id_in_use(&cmd.local_id);
                        match cmd.decide(in_use, ResourceId(Uuid::from_u128(i as u128 + 1))) {
                            Ok(event) => {
                                prop_assert!(state.apply_registered(&event).is_ok());
                                ids.push(event.resource_id);
                            }
                            Err(_) => prop_assert!(in_use),
                        }
                    }
                    Op::Retract(k) if !ids.is_empty() => {
                        let id = ids[k % ids.len()];
                        let status = state.status(id).map(|status| RegistrationFacts {
                            status,
                            registered_at: t(0),
                            registration_sequence: 1,
                        });
                        let decided = RetractRegistration { resource_id: id, reason: RetractionReason::DuplicateRegistration }
                            .decide(status, t(1), DAY);
                        match decided {
                            Ok(event) => prop_assert!(state.apply_retracted(&event).is_ok()),
                            Err(_) => prop_assert_eq!(state.status(id), Some(ResourceStatus::Retracted)),
                        }
                    }
                    Op::Retract(_) => {}
                }
            }
            let active: Vec<_> = state.resources().filter(|(_, s)| *s == ResourceStatus::Active).collect();
            let distinct: std::collections::BTreeSet<_> = active.iter().map(|(r, _)| r.local_id.clone()).collect();
            prop_assert_eq!(active.len(), distinct.len());
            prop_assert_eq!(active.len(), state.active_count());
        }
    }
}
