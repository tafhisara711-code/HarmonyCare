// Classification: SHARED_ENGINEERING
//! K3 audit records (TPS §5.2 K3; I-0 work package WP-04: every read and
//! write produces an audit record).
//!
//! PROVISIONAL (OD-014): records go to an append-only table that is not
//! hash-chained. TPS Table 5.3 names the Journal and the Attestation Log as
//! the system of record for audit. Records carry identifiers and codes only,
//! never request content.

use harmonycare_domain::policy::PolicyRef;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::error::StoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditOutcome {
    Accepted,
    Replayed,
    Denied,
    Invalid,
    Conflict,
    Served,
}

impl AuditOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Replayed => "replayed",
            Self::Denied => "denied",
            Self::Invalid => "invalid",
            Self::Conflict => "conflict",
            Self::Served => "served",
        }
    }
}

/// The policy decision behind an audited outcome, when one was made.
#[derive(Debug, Clone, Copy)]
pub enum PolicyOutcome {
    Permit(PolicyRef),
    Deny(PolicyRef),
}

#[derive(Debug, Clone)]
pub struct AuditEntry<'a> {
    pub actor_id: &'a str,
    pub action: &'a str,
    pub command_id: Option<Uuid>,
    pub policy: Option<PolicyOutcome>,
    pub outcome: AuditOutcome,
    pub reason_code: Option<&'a str>,
    pub journal_sequence: Option<i64>,
}

pub async fn record<'e>(
    executor: impl PgExecutor<'e>,
    entry: &AuditEntry<'_>,
) -> Result<(), StoreError> {
    let (decision, policy) = match entry.policy {
        Some(PolicyOutcome::Permit(p)) => (Some("permit"), Some(p)),
        Some(PolicyOutcome::Deny(p)) => (Some("deny"), Some(p)),
        None => (None, None),
    };
    sqlx::query(
        "INSERT INTO audit_records \
         (actor_id, action, command_id, policy_decision, policy_id, policy_version, \
          outcome, reason_code, journal_sequence) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(entry.actor_id)
    .bind(entry.action)
    .bind(entry.command_id)
    .bind(decision)
    .bind(policy.map(|p| p.id))
    .bind(policy.map(|p| p.version))
    .bind(entry.outcome.as_str())
    .bind(entry.reason_code)
    .bind(entry.journal_sequence)
    .execute(executor)
    .await?;
    Ok(())
}
