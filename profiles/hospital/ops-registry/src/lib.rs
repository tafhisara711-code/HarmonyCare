// Classification: SHARED_ENGINEERING
//! NovaOps ops-registry: the hospital profile's operational resource
//! registry (TPS §14.3), as an Operating Profile on the harmonyCare Core
//! (TPS §13.1; PDR-0004).
//!
//! It contributes, through [`harmonycare_runtime::profile::Profile`]:
//!
//! | Kind | Name | Notes |
//! | :--- | :--- | :--- |
//! | Command (A1) | `profile.hospital.ops.resource.register` | Compensated by `retract` within the reversibility window |
//! | Command (A1) | `profile.hospital.ops.resource.retract` | Compensated by registering again |
//! | Event 1.0 | `profile.hospital.ops.resource.registered` | Legacy slice-1 alias: `ops.resource.registered` |
//! | Event 1.0 | `profile.hospital.ops.resource.retracted` | |
//! | Query | `profile.hospital.ops.resource.list` | `GET /v0/profiles/hospital/ops/resources` |
//! | Roles | `profile.hospital.ops.registry.editor`, `.viewer` | Default K3 rules |
//!
//! Development only: synthetic data, no personal data, provisional names.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use harmonycare_domain::engine::{ActionClass, CommandSpec, Rejection, Reversal};
use harmonycare_domain::journal::{EventDraft, PolicyLabels, SchemaVersion};
use harmonycare_domain::policy::{ActionKind, PolicyRule, Purpose};
use harmonycare_runtime::api::AppState;
use harmonycare_runtime::profile::{
    BoxFuture, DecideContext, DecideError, Decision, PreparedCommand, Profile, Projection,
};
use serde_json::{Value, json};
use sqlx::PgConnection;
use sqlx::migrate::{Migration, Migrator};
use uuid::Uuid;

pub mod model;
mod routes;
pub mod store;

use model::{RegisterResource, ResourceId, RetractRegistration, subject_of};

/// Wire names: all inside the `profile.hospital` namespace (TPS §7.3 R3).
pub mod names {
    pub const NAMESPACE: &str = "profile.hospital";
    pub const REGISTER: &str = "profile.hospital.ops.resource.register";
    pub const RETRACT: &str = "profile.hospital.ops.resource.retract";
    pub const REGISTERED: &str = "profile.hospital.ops.resource.registered";
    pub const RETRACTED: &str = "profile.hospital.ops.resource.retracted";
    /// Event type written by slice 1, before the profile split. Read-only.
    pub const LEGACY_REGISTERED_V0: &str = "ops.resource.registered";
    pub const LIST: &str = "profile.hospital.ops.resource.list";
    pub const EDITOR: &str = "profile.hospital.ops.registry.editor";
    pub const VIEWER: &str = "profile.hospital.ops.registry.viewer";
    pub const PROJECTION: &str = "profile.hospital.ops.resources";
    pub const RESOURCES_PATH: &str = "/v0/profiles/hospital/ops/resources";
}

/// Schema version of both registry events.
pub const EVENT_SCHEMA: SchemaVersion = SchemaVersion::new(1, 0);

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// The profile, with its reversibility window.
#[derive(Debug, Clone, Copy)]
pub struct HospitalOpsRegistry {
    reversal_window: Duration,
}

impl HospitalOpsRegistry {
    /// Default reversibility window: a configurable parameter with a
    /// documented default (TPS Chapter 20 convention), not a TPS value.
    pub const DEFAULT_REVERSAL_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);

    pub fn new() -> Self {
        Self::with_reversal_window(Self::DEFAULT_REVERSAL_WINDOW)
    }

    pub fn with_reversal_window(reversal_window: Duration) -> Self {
        Self { reversal_window }
    }

    pub fn reversal_window(&self) -> Duration {
        self.reversal_window
    }
}

impl Default for HospitalOpsRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl Profile for HospitalOpsRegistry {
    fn namespace(&self) -> &'static str {
        names::NAMESPACE
    }

    fn migrations(&self) -> Vec<Migration> {
        MIGRATOR.iter().cloned().collect()
    }

    fn commands(&self) -> Vec<CommandSpec> {
        vec![
            CommandSpec {
                name: names::REGISTER,
                action_class: ActionClass::A1,
                reversal: Some(Reversal {
                    compensated_by: names::RETRACT,
                    window: self.reversal_window,
                }),
            },
            CommandSpec {
                name: names::RETRACT,
                action_class: ActionClass::A1,
                reversal: Some(Reversal {
                    compensated_by: names::REGISTER,
                    window: self.reversal_window,
                }),
            },
        ]
    }

    fn decode(&self, command: &str, body: &Value) -> Result<Box<dyn PreparedCommand>, Rejection> {
        let malformed = |e: serde_json::Error| {
            Rejection::invalid(
                "command.malformed_body",
                format!("body does not match {command}: {e}"),
            )
        };
        match command {
            names::REGISTER => Ok(Box::new(PreparedRegister(
                serde_json::from_value(body.clone()).map_err(malformed)?,
            ))),
            names::RETRACT => Ok(Box::new(PreparedRetract {
                command: serde_json::from_value(body.clone()).map_err(malformed)?,
                window: self.reversal_window,
            })),
            other => Err(Rejection::invalid(
                "command.unknown_type",
                format!("unknown command type {other:?}"),
            )),
        }
    }

    fn projections(&self) -> Vec<Arc<dyn Projection>> {
        vec![Arc::new(store::ResourcesProjection)]
    }

    fn policy_rules(&self) -> Vec<PolicyRule> {
        const OPERATIONS: &[Purpose] = &[Purpose::Operations];
        vec![
            PolicyRule {
                kind: ActionKind::Command,
                action: names::REGISTER,
                any_of_roles: &[names::EDITOR],
                purposes: OPERATIONS,
                max_class: ActionClass::A1,
            },
            PolicyRule {
                kind: ActionKind::Command,
                action: names::RETRACT,
                any_of_roles: &[names::EDITOR],
                purposes: OPERATIONS,
                max_class: ActionClass::A1,
            },
            PolicyRule {
                kind: ActionKind::Query,
                action: names::LIST,
                any_of_roles: &[names::VIEWER, names::EDITOR],
                purposes: OPERATIONS,
                max_class: ActionClass::A0,
            },
        ]
    }

    fn routes(&self) -> Router<AppState> {
        routes::router()
    }
}

fn draft(
    event_type: &'static str,
    subject: String,
    payload: Value,
    ctx: &DecideContext<'_>,
) -> EventDraft {
    EventDraft {
        event_type,
        schema_version: EVENT_SCHEMA,
        subject,
        payload,
        valid_time: ctx.now,
        labels: PolicyLabels::synthetic_operational(),
    }
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, DecideError> {
    serde_json::to_value(value).map_err(|e| {
        DecideError::Store(harmonycare_runtime::error::StoreError::inconsistent(
            e.to_string(),
        ))
    })
}

#[derive(Debug)]
struct PreparedRegister(RegisterResource);

impl PreparedCommand for PreparedRegister {
    fn validate(&self) -> Result<(), Rejection> {
        self.0.validate()
    }

    fn decide<'a>(
        &'a self,
        ctx: DecideContext<'a>,
        conn: &'a mut PgConnection,
    ) -> BoxFuture<'a, Result<Decision, DecideError>> {
        Box::pin(async move {
            let in_use = store::local_id_in_use(conn, &self.0.local_id).await?;
            let id = ResourceId(Uuid::new_v4());
            let event = self.0.decide(in_use, id)?;
            Ok(Decision {
                drafts: vec![draft(
                    names::REGISTERED,
                    subject_of(id),
                    to_value(&event)?,
                    &ctx,
                )],
                result: json!({ "resource_id": id, "status": "active" }),
            })
        })
    }
}

#[derive(Debug)]
struct PreparedRetract {
    command: RetractRegistration,
    window: Duration,
}

impl PreparedCommand for PreparedRetract {
    fn validate(&self) -> Result<(), Rejection> {
        Ok(())
    }

    fn decide<'a>(
        &'a self,
        ctx: DecideContext<'a>,
        conn: &'a mut PgConnection,
    ) -> BoxFuture<'a, Result<Decision, DecideError>> {
        Box::pin(async move {
            let facts = store::registration_facts(conn, self.command.resource_id).await?;
            let event = self.command.decide(facts, ctx.now, self.window)?;
            Ok(Decision {
                drafts: vec![draft(
                    names::RETRACTED,
                    subject_of(event.resource_id),
                    to_value(&event)?,
                    &ctx,
                )],
                result: json!({ "resource_id": event.resource_id, "status": "retracted" }),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmonycare_domain::engine::validate_catalogue;
    use harmonycare_domain::naming::namespace_of;

    #[test]
    fn the_catalogue_is_valid_and_every_a1_is_reversible() {
        let profile = HospitalOpsRegistry::new();
        let commands = profile.commands();
        assert_eq!(validate_catalogue(&commands), Ok(()));
        for spec in &commands {
            let reversal = spec.reversal.expect("A1 commands declare a compensation");
            assert!(commands.iter().any(|c| c.name == reversal.compensated_by));
            assert_eq!(
                reversal.window,
                HospitalOpsRegistry::DEFAULT_REVERSAL_WINDOW
            );
        }
    }

    #[test]
    fn every_name_is_inside_the_profile_namespace() {
        for name in [
            names::REGISTER,
            names::RETRACT,
            names::REGISTERED,
            names::RETRACTED,
            names::LIST,
            names::EDITOR,
            names::VIEWER,
            names::PROJECTION,
        ] {
            assert!(namespace_of(name).is_ok(), "{name}");
            assert!(name.starts_with("profile.hospital."), "{name}");
        }
    }

    #[test]
    fn migrations_stay_in_the_profile_range() {
        let profile = HospitalOpsRegistry::new();
        let versions: Vec<i64> = profile.migrations().iter().map(|m| m.version).collect();
        assert_eq!(versions, vec![1001]);
    }

    #[test]
    fn decode_refuses_unknown_fields_and_values() {
        let profile = HospitalOpsRegistry::new();
        let good = json!({
            "kind": "bed_space",
            "local_id": {"namespace": "synthetic.example.org", "value": "BED-7"},
            "display_name": "Synthetic Bed 7"
        });
        assert!(profile.decode(names::REGISTER, &good).is_ok());
        let mut extra = good.clone();
        extra["patient_id"] = json!("x");
        assert_eq!(
            profile
                .decode(names::REGISTER, &extra)
                .expect_err("expected an error")
                .code(),
            "command.malformed_body"
        );
        let retract = json!({"resource_id": Uuid::nil(), "reason": "because"});
        assert_eq!(
            profile
                .decode(names::RETRACT, &retract)
                .expect_err("expected an error")
                .code(),
            "command.malformed_body"
        );
    }
}
