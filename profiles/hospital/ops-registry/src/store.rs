// Classification: SHARED_ENGINEERING
//! The registry's PostgreSQL projection and queries.
//!
//! The projection folds registry events from the Journal into
//! `hospital_ops_resources`. It accepts the current event types and the
//! slice-1 legacy type `ops.resource.registered` (same payload; envelope
//! upcast by the Core). Schema versions are read under TPS §7.3 R4.

use chrono::{DateTime, Utc};
use harmonycare_domain::journal::{JournalEvent, SchemaVersion, format_time};
use harmonycare_runtime::error::{StoreError, from_db_sequence, to_db_sequence};
use harmonycare_runtime::profile::{BoxFuture, Projection};
use harmonycare_runtime::projection;
use serde::Serialize;
use sqlx::{PgConnection, PgPool, Row};
use uuid::Uuid;

use crate::model::{
    LocalIdentifier, RegistrationFacts, ResourceId, ResourceRegistered, ResourceRetracted,
    ResourceStatus,
};
use crate::names;

/// The schema version this reader understands for both event types.
pub const READER: SchemaVersion = SchemaVersion::new(1, 0);

#[derive(Debug, Default, Clone, Copy)]
pub struct ResourcesProjection;

impl Projection for ResourcesProjection {
    fn name(&self) -> &'static str {
        names::PROJECTION
    }

    fn apply<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        event: &'a JournalEvent,
    ) -> BoxFuture<'a, Result<(), StoreError>> {
        Box::pin(async move {
            match event.event_type.as_str() {
                names::REGISTERED | names::LEGACY_REGISTERED_V0 => {
                    let payload: ResourceRegistered = decode(event)?;
                    apply_registered(conn, event, &payload).await
                }
                names::RETRACTED => {
                    let payload: ResourceRetracted = decode(event)?;
                    apply_retracted(conn, event, &payload).await
                }
                _ => Ok(()),
            }
        })
    }

    fn reset<'a>(&'a self, conn: &'a mut PgConnection) -> BoxFuture<'a, Result<(), StoreError>> {
        Box::pin(async move {
            sqlx::query("DELETE FROM hospital_ops_resources")
                .execute(&mut *conn)
                .await?;
            Ok(())
        })
    }
}

fn decode<T: serde::de::DeserializeOwned>(event: &JournalEvent) -> Result<T, StoreError> {
    if !READER.reads(event.schema_version) {
        return Err(StoreError::inconsistent(format!(
            "event {}: no upcaster from {} schema {} to {READER}",
            event.sequence, event.event_type, event.schema_version
        )));
    }
    serde_json::from_value(event.payload.clone()).map_err(|e| {
        StoreError::inconsistent(format!("event {}: bad payload: {e}", event.sequence))
    })
}

fn time(event: &JournalEvent, value: &str, field: &str) -> Result<DateTime<Utc>, StoreError> {
    DateTime::parse_from_rfc3339(value)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|e| {
            StoreError::inconsistent(format!("event {}: bad {field}: {e}", event.sequence))
        })
}

async fn apply_registered(
    conn: &mut PgConnection,
    event: &JournalEvent,
    p: &ResourceRegistered,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO hospital_ops_resources \
         (resource_id, kind, local_id_namespace, local_id_value, display_name, valid_from, \
          registered_by, journal_sequence, status, registered_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'active', $9)",
    )
    .bind(p.resource_id.0)
    .bind(p.kind.as_str())
    .bind(&p.local_id.namespace)
    .bind(&p.local_id.value)
    .bind(&p.display_name)
    .bind(time(event, &event.valid_time, "valid_time")?)
    .bind(&event.provenance.actor_id)
    .bind(to_db_sequence(event.sequence)?)
    .bind(time(event, &event.record_time, "record_time")?)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn apply_retracted(
    conn: &mut PgConnection,
    event: &JournalEvent,
    p: &ResourceRetracted,
) -> Result<(), StoreError> {
    let updated = sqlx::query(
        "UPDATE hospital_ops_resources \
            SET status = 'retracted', retracted_at = $2, retracted_by = $3, \
                retraction_reason = $4, retracted_at_sequence = $5 \
          WHERE resource_id = $1 AND status = 'active'",
    )
    .bind(p.resource_id.0)
    .bind(time(event, &event.record_time, "record_time")?)
    .bind(&event.provenance.actor_id)
    .bind(p.reason.as_str())
    .bind(to_db_sequence(event.sequence)?)
    .execute(&mut *conn)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(StoreError::inconsistent(format!(
            "event {}: retraction of resource {} that is not active",
            event.sequence, p.resource_id
        )));
    }
    Ok(())
}

/// Whether an active resource holds this local identifier. Call it under
/// the Journal head lock.
pub async fn local_id_in_use(
    conn: &mut PgConnection,
    local_id: &LocalIdentifier,
) -> Result<bool, StoreError> {
    let found = sqlx::query(
        "SELECT 1 FROM hospital_ops_resources \
         WHERE local_id_namespace = $1 AND local_id_value = $2 AND status = 'active'",
    )
    .bind(&local_id.namespace)
    .bind(&local_id.value)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(found.is_some())
}

/// What a retraction needs about the registration. Call it under the
/// Journal head lock.
pub async fn registration_facts(
    conn: &mut PgConnection,
    id: ResourceId,
) -> Result<Option<RegistrationFacts>, StoreError> {
    let Some(row) = sqlx::query(
        "SELECT status, registered_at, journal_sequence FROM hospital_ops_resources WHERE resource_id = $1",
    )
    .bind(id.0)
    .fetch_optional(&mut *conn)
    .await?
    else {
        return Ok(None);
    };
    let status = match row.try_get::<String, _>("status")?.as_str() {
        "active" => ResourceStatus::Active,
        "retracted" => ResourceStatus::Retracted,
        other => {
            return Err(StoreError::inconsistent(format!(
                "unknown status {other:?}"
            )));
        }
    };
    Ok(Some(RegistrationFacts {
        status,
        registered_at: row.try_get("registered_at")?,
        registration_sequence: from_db_sequence(row.try_get("journal_sequence")?)?,
    }))
}

/// One registered resource, as served to readers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResourceView {
    pub resource_id: Uuid,
    pub kind: String,
    pub local_id: LocalIdentifier,
    pub display_name: String,
    pub status: String,
    pub valid_from: String,
    pub registered_at: String,
    pub registered_by: String,
    pub journal_sequence: u64,
    pub retraction: Option<RetractionView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RetractionView {
    pub reason: String,
    pub retracted_at: String,
    pub retracted_by: String,
    pub journal_sequence: u64,
}

/// The registry as of one projection checkpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegistrySnapshot {
    pub as_of_sequence: u64,
    pub resources: Vec<ResourceView>,
}

/// Reads the registry and its checkpoint in one consistent snapshot.
pub async fn snapshot(pool: &PgPool) -> Result<RegistrySnapshot, StoreError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let as_of_sequence = projection::checkpoint(&mut *tx, names::PROJECTION).await?;
    let rows = sqlx::query(
        "SELECT resource_id, kind, local_id_namespace, local_id_value, display_name, status, \
                valid_from, registered_at, registered_by, journal_sequence, retracted_at, \
                retracted_by, retraction_reason, retracted_at_sequence \
         FROM hospital_ops_resources ORDER BY journal_sequence",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let resources = rows
        .iter()
        .map(|row| {
            let retraction = match row.try_get::<Option<i64>, _>("retracted_at_sequence")? {
                None => None,
                Some(seq) => Some(RetractionView {
                    reason: row.try_get("retraction_reason")?,
                    retracted_at: format_time(row.try_get::<DateTime<Utc>, _>("retracted_at")?),
                    retracted_by: row.try_get("retracted_by")?,
                    journal_sequence: from_db_sequence(seq)?,
                }),
            };
            Ok(ResourceView {
                resource_id: row.try_get("resource_id")?,
                kind: row.try_get("kind")?,
                local_id: LocalIdentifier {
                    namespace: row.try_get("local_id_namespace")?,
                    value: row.try_get("local_id_value")?,
                },
                display_name: row.try_get("display_name")?,
                status: row.try_get("status")?,
                valid_from: format_time(row.try_get::<DateTime<Utc>, _>("valid_from")?),
                registered_at: format_time(row.try_get::<DateTime<Utc>, _>("registered_at")?),
                registered_by: row.try_get("registered_by")?,
                journal_sequence: from_db_sequence(row.try_get("journal_sequence")?)?,
                retraction,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    Ok(RegistrySnapshot {
        as_of_sequence,
        resources,
    })
}
