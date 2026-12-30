-- Classification: SHARED_ENGINEERING
--
-- K5 command receipts and K3 audit records for the development slice
-- (PDR-0003). PROVISIONAL storage layout; not an admitted contract.

-- One receipt per accepted command, written in the same transaction as its
-- Journal events. The command_id is the client-generated idempotency key
-- (TPS 9.4, 21.1): a retry finds the receipt and has no further effect.
CREATE TABLE command_receipts (
    command_id           UUID PRIMARY KEY,
    actor_id             TEXT NOT NULL,
    command_type         TEXT NOT NULL,
    request_fingerprint  BYTEA NOT NULL CHECK (octet_length(request_fingerprint) = 32),
    first_sequence       BIGINT NOT NULL REFERENCES journal_events (sequence),
    last_sequence        BIGINT NOT NULL REFERENCES journal_events (sequence),
    result               JSONB NOT NULL,
    accepted_at          TIMESTAMPTZ NOT NULL,
    CHECK (first_sequence <= last_sequence)
);

-- One record per decision on an identified actor's request: accepted,
-- replayed, denied, invalid, conflict, or served (for reads). Requests
-- without an identified actor are logged by K12 tracing only.
-- OD-014: TPS Table 5.3 makes the Journal and the Attestation Log the system
-- of record for audit; this separate, unchained table is provisional.
CREATE TABLE audit_records (
    record_id         BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    recorded_at       TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    actor_id          TEXT NOT NULL,
    action            TEXT NOT NULL,
    command_id        UUID,
    policy_decision   TEXT CHECK (policy_decision IN ('permit', 'deny')),
    policy_id         TEXT,
    policy_version    TEXT,
    outcome           TEXT NOT NULL
        CHECK (outcome IN ('accepted', 'replayed', 'denied', 'invalid', 'conflict', 'served')),
    reason_code       TEXT,
    journal_sequence  BIGINT REFERENCES journal_events (sequence)
);

CREATE INDEX audit_records_command_id_idx ON audit_records (command_id);

CREATE TRIGGER command_receipts_append_only
    BEFORE UPDATE OR DELETE ON command_receipts
    FOR EACH ROW EXECUTE FUNCTION harmonycare_reject_mutation();

CREATE TRIGGER command_receipts_no_truncate
    BEFORE TRUNCATE ON command_receipts
    FOR EACH STATEMENT EXECUTE FUNCTION harmonycare_reject_mutation();

CREATE TRIGGER audit_records_append_only
    BEFORE UPDATE OR DELETE ON audit_records
    FOR EACH ROW EXECUTE FUNCTION harmonycare_reject_mutation();

CREATE TRIGGER audit_records_no_truncate
    BEFORE TRUNCATE ON audit_records
    FOR EACH STATEMENT EXECUTE FUNCTION harmonycare_reject_mutation();
