// Classification: SHARED_ENGINEERING
//! Queries. Every query is decided by policy (K3) and produces an audit
//! record, like a command. Profiles use [`Core::authorise_query`] and
//! [`Core::audit_served`] for their own read routes.

use harmonycare_domain::engine::ActionClass;
use harmonycare_domain::identity::Actor;
use harmonycare_domain::policy::{
    ActionKind, DenyReason, JOURNAL_HEAD_READ, PolicyDecision, PolicyRef, PolicyRequest, Purpose,
};
use tracing::warn;

use crate::audit::{self, AuditEntry, AuditOutcome, PolicyOutcome};
use crate::error::StoreError;
use crate::execution::Core;
use crate::journal::{self, JournalHead};

#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    #[error("denied by {}/{}: {reason}", policy.id, policy.version)]
    Denied {
        reason: DenyReason,
        policy: PolicyRef,
    },
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Core {
    #[tracing::instrument(name = "query", skip_all, fields(actor = %actor.id, query = JOURNAL_HEAD_READ))]
    pub async fn journal_head(&self, actor: &Actor) -> Result<JournalHead, QueryError> {
        let policy = self.authorise_query(actor, JOURNAL_HEAD_READ).await?;
        let head = journal::read_head(self.pool()).await?;
        self.audit_served(actor, JOURNAL_HEAD_READ, policy).await?;
        Ok(head)
    }

    /// Decides a read (action class A0). A denial is audited here.
    pub async fn authorise_query(
        &self,
        actor: &Actor,
        query: &str,
    ) -> Result<PolicyRef, QueryError> {
        match self.policy().decide(&PolicyRequest {
            actor,
            kind: ActionKind::Query,
            action: query,
            action_class: ActionClass::A0,
            purpose: Purpose::Operations,
        }) {
            PolicyDecision::Permit { policy } => Ok(policy),
            PolicyDecision::Deny { policy, reason } => {
                warn!(reason = reason.code(), "query denied by policy");
                self.audit_refusal(
                    actor,
                    query,
                    None,
                    Some(PolicyOutcome::Deny(policy)),
                    AuditOutcome::Denied,
                    reason.code(),
                )
                .await?;
                Err(QueryError::Denied { reason, policy })
            }
        }
    }

    /// Records that a permitted read was served.
    pub async fn audit_served(
        &self,
        actor: &Actor,
        query: &str,
        policy: PolicyRef,
    ) -> Result<(), StoreError> {
        audit::record(
            self.pool(),
            &AuditEntry {
                actor_id: actor.id.as_str(),
                action: query,
                command_id: None,
                policy: Some(PolicyOutcome::Permit(policy)),
                outcome: AuditOutcome::Served,
                reason_code: None,
                journal_sequence: None,
            },
        )
        .await
    }
}
