// Classification: SHARED_ENGINEERING
//! K2 projection machinery: checkpoints, in-order application, catch-up and
//! rebuild (TPS §21.1: every read model is a fold over the Journal that can
//! be rebuilt from it).
//!
//! The Core owns the mechanism; profiles own their projections (see
//! [`crate::profile::Projection`]). Each projection has a checkpoint row
//! holding the last Journal sequence it applied. Within a command, every
//! projection is updated in the same transaction as the Journal append.

use std::sync::Arc;

use sqlx::{PgConnection, PgExecutor, PgPool, Row};

use crate::error::{StoreError, from_db_sequence, to_db_sequence};
use crate::journal;
use crate::profile::Projection;

const REPLAY_BATCH: i64 = 500;

/// Creates a zero checkpoint for each projection that has none. A new
/// projection on an existing Journal is then filled by [`catch_up`].
pub async fn ensure_checkpoints(
    pool: &PgPool,
    projections: &[Arc<dyn Projection>],
) -> Result<(), StoreError> {
    for p in projections {
        sqlx::query(
            "INSERT INTO projection_checkpoints (projection, last_sequence) VALUES ($1, 0) \
             ON CONFLICT (projection) DO NOTHING",
        )
        .bind(p.name())
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn checkpoint<'e>(executor: impl PgExecutor<'e>, name: &str) -> Result<u64, StoreError> {
    let last: i64 =
        sqlx::query("SELECT last_sequence FROM projection_checkpoints WHERE projection = $1")
            .bind(name)
            .fetch_one(executor)
            .await?
            .try_get("last_sequence")?;
    from_db_sequence(last)
}

/// Advances a checkpoint by exactly one, taking the row lock that orders
/// concurrent appliers. Refuses an out-of-order event.
async fn advance(conn: &mut PgConnection, name: &str, sequence: u64) -> Result<(), StoreError> {
    let sequence = to_db_sequence(sequence)?;
    let advanced = sqlx::query(
        "UPDATE projection_checkpoints SET last_sequence = $1 \
         WHERE projection = $2 AND last_sequence = $1 - 1",
    )
    .bind(sequence)
    .bind(name)
    .execute(&mut *conn)
    .await?;
    if advanced.rows_affected() != 1 {
        return Err(StoreError::inconsistent(format!(
            "projection {name} cannot apply event {sequence} out of order"
        )));
    }
    Ok(())
}

/// Applies one newly appended event to every projection.
pub async fn apply_all(
    conn: &mut PgConnection,
    projections: &[Arc<dyn Projection>],
    event: &harmonycare_domain::journal::JournalEvent,
) -> Result<(), StoreError> {
    for p in projections {
        advance(conn, p.name(), event.sequence).await?;
        p.apply(conn, event).await?;
    }
    Ok(())
}

/// Applies, per projection, every Journal event after its checkpoint.
/// Returns the number of applications. Normally zero, because projections
/// are updated synchronously; it matters after a rebuild, a lost
/// projection, or a newly added projection.
pub async fn catch_up(
    pool: &PgPool,
    projections: &[Arc<dyn Projection>],
) -> Result<u64, StoreError> {
    let mut total = 0;
    for p in projections {
        let mut tx = pool.begin().await?;
        total += replay(&mut tx, p.as_ref()).await?;
        tx.commit().await?;
    }
    Ok(total)
}

/// Discards one projection and rebuilds it from the Journal in a single
/// transaction. Returns how many events were replayed.
pub async fn rebuild(pool: &PgPool, projection: &dyn Projection) -> Result<u64, StoreError> {
    let mut tx = pool.begin().await?;
    lock(&mut tx, projection.name()).await?;
    projection.reset(&mut tx).await?;
    sqlx::query("UPDATE projection_checkpoints SET last_sequence = 0 WHERE projection = $1")
        .bind(projection.name())
        .execute(&mut *tx)
        .await?;
    let applied = replay(&mut tx, projection).await?;
    tx.commit().await?;
    Ok(applied)
}

async fn lock(conn: &mut PgConnection, name: &str) -> Result<u64, StoreError> {
    let last: i64 = sqlx::query(
        "SELECT last_sequence FROM projection_checkpoints WHERE projection = $1 FOR UPDATE",
    )
    .bind(name)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| StoreError::inconsistent(format!("projection {name} has no checkpoint")))?
    .try_get("last_sequence")?;
    from_db_sequence(last)
}

async fn replay(conn: &mut PgConnection, projection: &dyn Projection) -> Result<u64, StoreError> {
    let mut after = lock(conn, projection.name()).await?;
    let mut applied = 0;
    loop {
        let batch = journal::events_after(conn, after, REPLAY_BATCH).await?;
        let Some(last) = batch.last() else { break };
        after = last.event.sequence;
        for stored in &batch {
            advance(conn, projection.name(), stored.event.sequence).await?;
            projection.apply(conn, &stored.event).await?;
            applied += 1;
        }
    }
    Ok(applied)
}
