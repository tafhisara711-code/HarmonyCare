-- Classification: SHARED_ENGINEERING
--
-- K1 Institutional Journal: storage for the development slice (PDR-0003).
-- TPS 5.2 and 21.1: append-only, hash-chained, PostgreSQL-backed.
-- PROVISIONAL storage layout; not an admitted contract.

-- The Journal head. Exactly one row. It names the single institution that
-- owns and writes this Journal (S1) and caches the chain position. Appends
-- lock this row, which serializes writers and keeps the sequence gapless.
CREATE TABLE journal_head (
    singleton       BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    institution_id  TEXT NOT NULL CHECK (institution_id ~ '^[a-z0-9.-]{3,128}$'),
    last_sequence   BIGINT NOT NULL CHECK (last_sequence >= 0),
    last_hash       BYTEA NOT NULL CHECK (octet_length(last_hash) = 32),
    initialised_at  TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp()
);

-- One row per event. `canonical` holds enc(e_n) exactly as hashed:
-- hash = SHA-256(prev_hash || canonical). The other columns are copies for
-- indexing and querying; verification checks that they agree.
CREATE TABLE journal_events (
    sequence        BIGINT PRIMARY KEY CHECK (sequence >= 1),
    event_id        UUID NOT NULL UNIQUE,
    event_type      TEXT NOT NULL,
    schema_version  INTEGER NOT NULL CHECK (schema_version >= 1),
    subject         TEXT NOT NULL,
    command_id      UUID NOT NULL,
    valid_time      TIMESTAMPTZ NOT NULL,
    record_time     TIMESTAMPTZ NOT NULL,
    payload         JSONB NOT NULL,
    canonical       BYTEA NOT NULL,
    prev_hash       BYTEA NOT NULL CHECK (octet_length(prev_hash) = 32),
    hash            BYTEA NOT NULL UNIQUE CHECK (octet_length(hash) = 32)
);

CREATE INDEX journal_events_command_id_idx ON journal_events (command_id);
CREATE INDEX journal_events_subject_idx ON journal_events (subject);

-- Append-only enforcement in the database, as defence in depth. A role that
-- can disable triggers can still bypass this; the hash chain detects that.
CREATE FUNCTION harmonycare_reject_mutation() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'harmonycare: % on % is not permitted: the table is append-only', TG_OP, TG_TABLE_NAME
        USING ERRCODE = 'integrity_constraint_violation';
END;
$$;

CREATE TRIGGER journal_events_append_only
    BEFORE UPDATE OR DELETE ON journal_events
    FOR EACH ROW EXECUTE FUNCTION harmonycare_reject_mutation();

CREATE TRIGGER journal_events_no_truncate
    BEFORE TRUNCATE ON journal_events
    FOR EACH STATEMENT EXECUTE FUNCTION harmonycare_reject_mutation();
