// Classification: SHARED_ENGINEERING
//! K5 Execution Engine runtime: carries one command from decoding to a
//! committed Journal append (TPS §9.1, §9.3, §9.4, §21.1).
//!
//! Order of checks: look up the command in the catalogue → the owning
//! profile decodes it → policy (K3) → approval gate and validation (K5) →
//! one transaction that locks the Journal head, checks idempotency, lets the
//! profile decide against current state, appends events (K1), updates every
//! projection (K2), writes the receipt and the audit record, then commits.
//! A refusal at any step changes no institutional state; it is recorded as
//! an audit record.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use harmonycare_domain::engine::{
    CatalogueError, CommandId, CommandSpec, Rejection, approval_gate, request_fingerprint,
    validate_catalogue,
};
use harmonycare_domain::identity::Actor;
use harmonycare_domain::journal::{InstitutionId, Provenance, SealContext, seal};
use harmonycare_domain::naming::namespace_of;
use harmonycare_domain::policy::{
    ActionKind, DenyReason, PolicyDecision, PolicyDecisionPoint, PolicyRef, PolicyRequest, Purpose,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgConnection, PgPool, Row};
use tracing::{info, warn};
use uuid::Uuid;

use crate::SOURCE;
use crate::audit::{self, AuditEntry, AuditOutcome, PolicyOutcome};
use crate::error::{StoreError, from_db_sequence, to_db_sequence};
use crate::profile::{DecideContext, DecideError, Profile, Projection};
use crate::{journal, projection};

/// Command name → (specification, owning profile).
type CommandIndex = HashMap<&'static str, (CommandSpec, Arc<dyn Profile>)>;

/// Audit action name for a request whose command type was not recognised.
/// Raw client input is never written to the audit trail.
const UNRECOGNISED_COMMAND: &str = "core.command.unrecognised";

/// The Core services of one institution, shared by all requests.
#[derive(Debug, Clone)]
pub struct Core {
    pool: PgPool,
    institution: InstitutionId,
    policy: Arc<dyn PolicyDecisionPoint>,
    commands: Arc<CommandIndex>,
    projections: Arc<Vec<Arc<dyn Projection>>>,
}

/// A command as received from a client.
#[derive(Debug, Clone)]
pub struct CommandRequest {
    pub command_id: Uuid,
    pub command_type: String,
    pub body: Value,
}

/// What a client receives for an accepted command, and again for a replay.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CommandReceipt {
    pub command_id: Uuid,
    pub first_sequence: u64,
    pub last_sequence: u64,
    pub result: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SubmitOutcome {
    /// The command took effect now.
    Accepted(CommandReceipt),
    /// The command had already taken effect; nothing new happened.
    Replayed(CommandReceipt),
}

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error(transparent)]
    Rejected(Rejection),
    #[error("denied by {}/{}: {reason}", policy.id, policy.version)]
    Denied {
        reason: DenyReason,
        policy: PolicyRef,
    },
    #[error("command_id {0} was already used for a different request")]
    IdempotencyConflict(Uuid),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<sqlx::Error> for CommandError {
    fn from(err: sqlx::Error) -> Self {
        Self::Store(StoreError::Database(err))
    }
}

impl Core {
    /// Assembles the Core with its compiled-in profiles. Refuses a command
    /// catalogue that breaks the engine's rules (namespacing, uniqueness,
    /// declared compensation for A1 and A3).
    pub fn new(
        pool: PgPool,
        institution: InstitutionId,
        policy: Arc<dyn PolicyDecisionPoint>,
        profiles: &[Arc<dyn Profile>],
    ) -> Result<Self, CatalogueError> {
        let mut specs = Vec::new();
        let mut commands = HashMap::new();
        let mut projections = Vec::new();
        for profile in profiles {
            for spec in profile.commands() {
                specs.push(spec);
                commands.insert(spec.name, (spec, Arc::clone(profile)));
            }
            projections.extend(profile.projections());
        }
        validate_catalogue(&specs)?;
        Ok(Self {
            pool,
            institution,
            policy,
            commands: Arc::new(commands),
            projections: Arc::new(projections),
        })
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub fn institution(&self) -> &InstitutionId {
        &self.institution
    }

    pub fn projections(&self) -> &[Arc<dyn Projection>] {
        &self.projections
    }

    /// The command catalogue, sorted by name.
    pub fn catalogue(&self) -> Vec<CommandSpec> {
        let mut specs: Vec<CommandSpec> = self.commands.values().map(|(s, _)| *s).collect();
        specs.sort_by_key(|s| s.name);
        specs
    }

    pub(crate) fn policy(&self) -> &dyn PolicyDecisionPoint {
        self.policy.as_ref()
    }

    /// Records a command request whose envelope could not be read at all.
    pub async fn record_unreadable_command(
        &self,
        actor: &Actor,
        reason_code: &str,
    ) -> Result<(), StoreError> {
        warn!(actor = %actor.id, reason = reason_code, "command envelope rejected");
        self.audit_refusal(
            actor,
            UNRECOGNISED_COMMAND,
            None,
            None,
            AuditOutcome::Invalid,
            reason_code,
        )
        .await
    }

    /// Submits one command on behalf of an identified actor.
    #[tracing::instrument(
        name = "command",
        skip_all,
        fields(actor = %actor.id, command_id = %request.command_id, command_type = %request.command_type)
    )]
    pub async fn submit(
        &self,
        actor: &Actor,
        request: CommandRequest,
    ) -> Result<SubmitOutcome, CommandError> {
        // Look up and decode (K5, via the owning profile).
        let command_id = match CommandId::new(request.command_id) {
            Ok(id) => id,
            Err(rejection) => {
                let action = self
                    .commands
                    .get_key_value(request.command_type.as_str())
                    .map_or(UNRECOGNISED_COMMAND, |(name, _)| *name);
                return self
                    .refuse(actor, action, Some(request.command_id), None, rejection)
                    .await;
            }
        };
        let Some((spec, profile)) = self.commands.get(request.command_type.as_str()) else {
            let rejection = Rejection::invalid(
                "command.unknown_type",
                format!("unknown command type {:?}", request.command_type),
            );
            return self
                .refuse(
                    actor,
                    UNRECOGNISED_COMMAND,
                    Some(request.command_id),
                    None,
                    rejection,
                )
                .await;
        };
        let action = spec.name;
        let class = spec.action_class;
        let prepared = match profile.decode(action, &request.body) {
            Ok(prepared) => prepared,
            Err(rejection) => {
                return self
                    .refuse(actor, action, Some(request.command_id), None, rejection)
                    .await;
            }
        };

        // Policy (K3). Deny by default.
        let decision = self.policy.decide(&PolicyRequest {
            actor,
            kind: ActionKind::Command,
            action,
            action_class: class,
            purpose: Purpose::Operations,
        });
        let policy = match decision {
            PolicyDecision::Permit { policy } => policy,
            PolicyDecision::Deny { policy, reason } => {
                warn!(reason = reason.code(), "command denied by policy");
                self.audit_refusal(
                    actor,
                    action,
                    Some(request.command_id),
                    Some(PolicyOutcome::Deny(policy)),
                    AuditOutcome::Denied,
                    reason.code(),
                )
                .await?;
                return Err(CommandError::Denied { reason, policy });
            }
        };
        let permit = Some(PolicyOutcome::Permit(policy));

        // Approval gate and stateless validation (K5).
        if let Err(rejection) = approval_gate(class).and_then(|()| prepared.validate()) {
            return self
                .refuse(actor, action, Some(request.command_id), permit, rejection)
                .await;
        }

        // One transaction from here to commit.
        let fingerprint = request_fingerprint(&actor.id, action, &request.body);
        let mut tx = self.pool.begin().await?;
        let head = journal::lock_head(&mut tx).await?;

        if let Some((stored_fingerprint, receipt)) = find_receipt(&mut tx, command_id).await? {
            if stored_fingerprint == fingerprint {
                audit::record(
                    &mut *tx,
                    &AuditEntry {
                        actor_id: actor.id.as_str(),
                        action,
                        command_id: Some(command_id.as_uuid()),
                        policy: permit,
                        outcome: AuditOutcome::Replayed,
                        reason_code: None,
                        journal_sequence: Some(to_db_sequence(receipt.last_sequence)?),
                    },
                )
                .await?;
                tx.commit().await?;
                info!("duplicate command replayed; no new effect");
                return Ok(SubmitOutcome::Replayed(receipt));
            }
            tx.rollback().await?;
            warn!("command_id reused for a different request");
            self.audit_refusal(
                actor,
                action,
                Some(command_id.as_uuid()),
                permit,
                AuditOutcome::Conflict,
                "command.idempotency_key_reused",
            )
            .await?;
            return Err(CommandError::IdempotencyConflict(command_id.as_uuid()));
        }

        // The profile decides against current state, under the head lock.
        let now = Utc::now();
        let decided = prepared
            .decide(DecideContext { actor, spec, now }, &mut tx)
            .await;
        let decision = match decided {
            Ok(decision) => decision,
            Err(DecideError::Rejected(rejection)) => {
                tx.rollback().await?;
                return self
                    .refuse(actor, action, Some(command_id.as_uuid()), permit, rejection)
                    .await;
            }
            Err(DecideError::Store(e)) => return Err(CommandError::Store(e)),
        };
        for draft in &decision.drafts {
            check_event_type(profile.namespace(), draft.event_type)?;
        }

        // Append (K1), project (K2), record receipt and audit, commit.
        let provenance = Provenance::for_command(actor, action, class, policy, SOURCE);
        let sealed = seal(
            &SealContext {
                institution: &self.institution,
                head_sequence: head.sequence,
                head_hash: head.hash,
                record_time: now,
                command_id,
                provenance: &provenance,
            },
            decision.drafts,
            Uuid::new_v4,
        );
        let new_head = journal::append(&mut tx, &head, &sealed).await?;
        for s in &sealed {
            projection::apply_all(&mut tx, &self.projections, &s.event).await?;
        }
        let receipt = CommandReceipt {
            command_id: command_id.as_uuid(),
            first_sequence: head.sequence + 1,
            last_sequence: new_head.sequence,
            result: decision.result,
        };
        insert_receipt(&mut tx, &receipt, actor, action, &fingerprint, now).await?;
        audit::record(
            &mut *tx,
            &AuditEntry {
                actor_id: actor.id.as_str(),
                action,
                command_id: Some(command_id.as_uuid()),
                policy: permit,
                outcome: AuditOutcome::Accepted,
                reason_code: None,
                journal_sequence: Some(to_db_sequence(new_head.sequence)?),
            },
        )
        .await?;
        tx.commit().await?;
        info!(
            sequence = new_head.sequence,
            hash = %new_head.hash,
            "command accepted and committed to the Journal"
        );
        Ok(SubmitOutcome::Accepted(receipt))
    }

    /// Audits an engine rejection and returns it as the command's error.
    async fn refuse(
        &self,
        actor: &Actor,
        action: &str,
        command_id: Option<Uuid>,
        policy: Option<PolicyOutcome>,
        rejection: Rejection,
    ) -> Result<SubmitOutcome, CommandError> {
        let outcome = match rejection {
            Rejection::PreconditionFailed { .. } => AuditOutcome::Conflict,
            Rejection::Invalid { .. } | Rejection::ApprovalUnavailable { .. } => {
                AuditOutcome::Invalid
            }
        };
        warn!(code = rejection.code(), "command rejected");
        self.audit_refusal(actor, action, command_id, policy, outcome, rejection.code())
            .await?;
        Err(CommandError::Rejected(rejection))
    }

    /// Writes the audit record for a refusal in its own transaction. If it
    /// cannot be written, the request fails rather than go unrecorded.
    pub(crate) async fn audit_refusal(
        &self,
        actor: &Actor,
        action: &str,
        command_id: Option<Uuid>,
        policy: Option<PolicyOutcome>,
        outcome: AuditOutcome,
        reason_code: &str,
    ) -> Result<(), StoreError> {
        audit::record(
            &self.pool,
            &AuditEntry {
                actor_id: actor.id.as_str(),
                action,
                command_id,
                policy,
                outcome,
                reason_code: Some(reason_code),
                journal_sequence: None,
            },
        )
        .await
    }
}

/// A profile may only emit namespaced events inside its own namespace
/// (TPS §7.3 R3). A violation is a programming error in the profile.
fn check_event_type(namespace: &str, event_type: &str) -> Result<(), StoreError> {
    namespace_of(event_type).map_err(|e| StoreError::inconsistent(e.to_string()))?;
    if !event_type.starts_with(&format!("{namespace}.")) {
        return Err(StoreError::inconsistent(format!(
            "event type {event_type} is outside the emitting profile's namespace {namespace}"
        )));
    }
    Ok(())
}

async fn find_receipt(
    conn: &mut PgConnection,
    command_id: CommandId,
) -> Result<Option<([u8; 32], CommandReceipt)>, StoreError> {
    let Some(row) = sqlx::query(
        "SELECT request_fingerprint, first_sequence, last_sequence, result \
         FROM command_receipts WHERE command_id = $1",
    )
    .bind(command_id.as_uuid())
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(None);
    };
    let fingerprint: Vec<u8> = row.try_get("request_fingerprint")?;
    let fingerprint = <[u8; 32]>::try_from(fingerprint.as_slice())
        .map_err(|_| StoreError::inconsistent("stored fingerprint is not 32 bytes"))?;
    Ok(Some((
        fingerprint,
        CommandReceipt {
            command_id: command_id.as_uuid(),
            first_sequence: from_db_sequence(row.try_get("first_sequence")?)?,
            last_sequence: from_db_sequence(row.try_get("last_sequence")?)?,
            result: row.try_get("result")?,
        },
    )))
}

async fn insert_receipt(
    conn: &mut PgConnection,
    receipt: &CommandReceipt,
    actor: &Actor,
    command_name: &str,
    fingerprint: &[u8; 32],
    accepted_at: chrono::DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO command_receipts \
         (command_id, actor_id, command_type, request_fingerprint, first_sequence, \
          last_sequence, result, accepted_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(receipt.command_id)
    .bind(actor.id.as_str())
    .bind(command_name)
    .bind(fingerprint.as_slice())
    .bind(to_db_sequence(receipt.first_sequence)?)
    .bind(to_db_sequence(receipt.last_sequence)?)
    .bind(&receipt.result)
    .bind(accepted_at)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::check_event_type;

    #[test]
    fn profiles_may_only_emit_events_in_their_own_namespace() {
        assert!(
            check_event_type(
                "profile.hospital",
                "profile.hospital.ops.resource.registered"
            )
            .is_ok()
        );
        assert!(check_event_type("profile.hospital", "core.journal.forged").is_err());
        assert!(
            check_event_type("profile.hospital", "profile.laboratory.result.released").is_err()
        );
        assert!(check_event_type("profile.hospital", "ops.resource.registered").is_err());
    }
}
