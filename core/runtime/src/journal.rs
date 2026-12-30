// Classification: SHARED_ENGINEERING
//! K1 Institutional Journal on PostgreSQL (TPS §5.2, §8.6, §21.1).
//!
//! Appends happen only inside a transaction that holds the lock on the single
//! `journal_head` row, so sequence numbers are gapless and the hash chain is
//! linear. Journal rows are never updated or deleted (database triggers
//! enforce this, and the hash chain detects a bypass).

use chrono::{DateTime, Utc};
use harmonycare_domain::journal::{
    ChainHash, ChainVerifier, GENESIS_HASH, InstitutionId, JournalEvent, SealedEvent, StoredLink,
    format_time,
};
use serde::Serialize;
use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool, Row};
use uuid::Uuid;

use crate::error::{StoreError, from_db_sequence, to_db_sequence};

/// The current end of the Journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JournalHead {
    pub institution_id: String,
    pub sequence: u64,
    #[serde(serialize_with = "serialize_hash")]
    pub hash: ChainHash,
}

fn serialize_hash<S: serde::Serializer>(hash: &ChainHash, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&hash.to_hex())
}

const VERIFY_BATCH: i64 = 500;

/// Creates the Journal head for `institution` on first start. On later starts
/// it refuses a database whose Journal belongs to another institution (S1).
pub async fn initialise(
    pool: &PgPool,
    institution: &InstitutionId,
) -> Result<JournalHead, StoreError> {
    sqlx::query(
        "INSERT INTO journal_head (institution_id, last_sequence, last_hash) \
         VALUES ($1, 0, $2) ON CONFLICT (singleton) DO NOTHING",
    )
    .bind(institution.as_str())
    .bind(GENESIS_HASH.as_bytes().as_slice())
    .execute(pool)
    .await?;
    let head = read_head(pool).await?;
    ensure_owner(&head, institution)?;
    Ok(head)
}

fn ensure_owner(head: &JournalHead, institution: &InstitutionId) -> Result<(), StoreError> {
    if head.institution_id != institution.as_str() {
        return Err(StoreError::InstitutionMismatch {
            configured: institution.as_str().to_owned(),
            recorded: head.institution_id.clone(),
        });
    }
    Ok(())
}

pub async fn read_head<'e>(executor: impl PgExecutor<'e>) -> Result<JournalHead, StoreError> {
    let row = sqlx::query("SELECT institution_id, last_sequence, last_hash FROM journal_head")
        .fetch_optional(executor)
        .await?
        .ok_or_else(|| {
            StoreError::inconsistent("the Journal head is missing; run initialise first")
        })?;
    head_from_row(&row)
}

/// Locks the Journal head for the rest of the transaction. Every append must
/// hold this lock.
pub async fn lock_head(conn: &mut PgConnection) -> Result<JournalHead, StoreError> {
    let row =
        sqlx::query("SELECT institution_id, last_sequence, last_hash FROM journal_head FOR UPDATE")
            .fetch_optional(&mut *conn)
            .await?
            .ok_or_else(|| StoreError::inconsistent("the Journal head is missing"))?;
    head_from_row(&row)
}

fn head_from_row(row: &sqlx::postgres::PgRow) -> Result<JournalHead, StoreError> {
    let hash: Vec<u8> = row.try_get("last_hash")?;
    Ok(JournalHead {
        institution_id: row.try_get("institution_id")?,
        sequence: from_db_sequence(row.try_get("last_sequence")?)?,
        hash: ChainHash::from_slice(&hash)
            .ok_or_else(|| StoreError::inconsistent("Journal head hash is not 32 bytes"))?,
    })
}

/// Appends sealed events after the locked head and advances the head.
/// The caller holds the head lock and commits or rolls back.
pub async fn append(
    conn: &mut PgConnection,
    head: &JournalHead,
    sealed: &[SealedEvent],
) -> Result<JournalHead, StoreError> {
    let mut expected_prev = head.hash;
    let mut expected_seq = head.sequence;
    for s in sealed {
        expected_seq += 1;
        if s.event.sequence != expected_seq || s.prev_hash != expected_prev {
            return Err(StoreError::inconsistent(
                "sealed events do not continue the locked Journal head",
            ));
        }
        sqlx::query(
            "INSERT INTO journal_events \
             (sequence, event_id, event_type, schema_version, subject, command_id, \
              valid_time, record_time, payload, canonical, prev_hash, hash) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        )
        .bind(to_db_sequence(s.event.sequence)?)
        .bind(s.event.event_id)
        .bind(&s.event.event_type)
        .bind(s.event.schema_version.to_string())
        .bind(&s.event.subject)
        .bind(s.event.command_id)
        .bind(s.valid_time)
        .bind(s.record_time)
        .bind(&s.event.payload)
        .bind(s.canonical.as_slice())
        .bind(s.prev_hash.as_bytes().as_slice())
        .bind(s.hash.as_bytes().as_slice())
        .execute(&mut *conn)
        .await?;
        expected_prev = s.hash;
    }
    let new_head = JournalHead {
        institution_id: head.institution_id.clone(),
        sequence: expected_seq,
        hash: expected_prev,
    };
    sqlx::query("UPDATE journal_head SET last_sequence = $1, last_hash = $2")
        .bind(to_db_sequence(new_head.sequence)?)
        .bind(new_head.hash.as_bytes().as_slice())
        .execute(&mut *conn)
        .await?;
    Ok(new_head)
}

/// A Journal row as stored, decoded from its canonical bytes.
#[derive(Debug, Clone)]
pub struct StoredEvent {
    pub event: JournalEvent,
    pub hash: ChainHash,
}

/// Reads up to `limit` events after `after`, in Journal order, decoding
/// each from the canonical bytes that the hash chain covers.
pub async fn events_after(
    conn: &mut PgConnection,
    after: u64,
    limit: i64,
) -> Result<Vec<StoredEvent>, StoreError> {
    let rows = sqlx::query(
        "SELECT sequence, canonical, hash FROM journal_events \
         WHERE sequence > $1 ORDER BY sequence LIMIT $2",
    )
    .bind(to_db_sequence(after)?)
    .bind(limit)
    .fetch_all(&mut *conn)
    .await?;
    rows.iter()
        .map(|row| {
            let canonical: Vec<u8> = row.try_get("canonical")?;
            let hash: Vec<u8> = row.try_get("hash")?;
            let event = JournalEvent::from_canonical_bytes(&canonical)
                .map_err(|e| StoreError::inconsistent(format!("undecodable Journal event: {e}")))?;
            Ok(StoredEvent {
                event,
                hash: ChainHash::from_slice(&hash)
                    .ok_or_else(|| StoreError::inconsistent("stored hash is not 32 bytes"))?,
            })
        })
        .collect()
}

/// Verifies the whole Journal: ownership, gapless sequence, hash links,
/// content hashes, agreement of stored columns with the canonical record,
/// and that the head matches the end of the chain. Returns the verified head.
pub async fn verify(pool: &PgPool, institution: &InstitutionId) -> Result<JournalHead, StoreError> {
    // A repeatable-read snapshot sees the head and the rows at one instant.
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let head = read_head(&mut *tx).await?;
    ensure_owner(&head, institution)?;

    let mut verifier = ChainVerifier::new(institution);
    let mut after = 0i64;
    loop {
        let rows = sqlx::query(
            "SELECT sequence, event_id, event_type, schema_version, subject, command_id, \
                    valid_time, record_time, payload, canonical, prev_hash, hash \
             FROM journal_events WHERE sequence > $1 ORDER BY sequence LIMIT $2",
        )
        .bind(after)
        .bind(VERIFY_BATCH)
        .fetch_all(&mut *tx)
        .await?;
        let Some(last) = rows.last() else { break };
        after = last.try_get("sequence")?;
        for row in &rows {
            check_row(&mut verifier, row)?;
        }
    }
    let (sequence, hash) = verifier.finish(head.sequence, head.hash)?;
    tx.commit().await?;
    Ok(JournalHead {
        institution_id: head.institution_id,
        sequence,
        hash,
    })
}

fn check_row(
    verifier: &mut ChainVerifier<'_>,
    row: &sqlx::postgres::PgRow,
) -> Result<(), StoreError> {
    let sequence = from_db_sequence(row.try_get("sequence")?)?;
    let hash_of = |column: &str| -> Result<ChainHash, StoreError> {
        let bytes: Vec<u8> = row.try_get(column)?;
        ChainHash::from_slice(&bytes).ok_or_else(|| {
            StoreError::inconsistent(format!("event {sequence}: {column} is not 32 bytes"))
        })
    };
    let canonical: Vec<u8> = row.try_get("canonical")?;
    let event = verifier.check(StoredLink {
        sequence,
        event_id: row.try_get::<Uuid, _>("event_id")?,
        prev_hash: hash_of("prev_hash")?,
        hash: hash_of("hash")?,
        canonical: &canonical,
    })?;

    let mismatch = |field: &str| {
        StoreError::inconsistent(format!(
            "event {sequence}: stored column {field} disagrees with the hashed record"
        ))
    };
    if row.try_get::<String, _>("event_type")? != event.event_type {
        return Err(mismatch("event_type"));
    }
    if row.try_get::<String, _>("schema_version")? != event.schema_version.to_string() {
        return Err(mismatch("schema_version"));
    }
    if row.try_get::<String, _>("subject")? != event.subject {
        return Err(mismatch("subject"));
    }
    if row.try_get::<Uuid, _>("command_id")? != event.command_id {
        return Err(mismatch("command_id"));
    }
    if format_time(row.try_get::<DateTime<Utc>, _>("valid_time")?) != event.valid_time {
        return Err(mismatch("valid_time"));
    }
    if format_time(row.try_get::<DateTime<Utc>, _>("record_time")?) != event.record_time {
        return Err(mismatch("record_time"));
    }
    if row.try_get::<Value, _>("payload")? != event.payload {
        return Err(mismatch("payload"));
    }
    Ok(())
}
