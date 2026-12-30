// Classification: SHARED_ENGINEERING
//! Storage-level errors.

use harmonycare_domain::journal::ChainError;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error(
        "this database's Journal belongs to institution {recorded:?}, not the configured \
         {configured:?}; refusing to write another institution's Journal (S1)"
    )]
    InstitutionMismatch {
        configured: String,
        recorded: String,
    },
    #[error("Journal integrity check failed: {0}")]
    Chain(#[from] ChainError),
    #[error("stored data is inconsistent: {0}")]
    Inconsistent(String),
}

impl StoreError {
    pub fn inconsistent(detail: impl Into<String>) -> Self {
        Self::Inconsistent(detail.into())
    }
}

/// Converts a Journal position to the database's signed integer type.
pub fn to_db_sequence(sequence: u64) -> Result<i64, StoreError> {
    i64::try_from(sequence).map_err(|_| StoreError::inconsistent("sequence exceeds BIGINT"))
}

/// Converts a database position back to a Journal position.
pub fn from_db_sequence(sequence: i64) -> Result<u64, StoreError> {
    u64::try_from(sequence).map_err(|_| StoreError::inconsistent("negative sequence in storage"))
}
