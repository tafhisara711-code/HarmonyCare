-- Classification: SHARED_ENGINEERING
--
-- K2 query projection for the operational resource registry (TPS 14.3,
-- 21.1: every read model is a projection that can be rebuilt from the
-- Journal). PROVISIONAL storage layout; not an admitted contract.
--
-- Projections are derived data. Unlike the Journal they may be wiped and
-- rebuilt, so they carry no append-only trigger.

CREATE TABLE projection_checkpoints (
    projection     TEXT PRIMARY KEY,
    last_sequence  BIGINT NOT NULL CHECK (last_sequence >= 0)
);

INSERT INTO projection_checkpoints (projection, last_sequence) VALUES ('ops_resources', 0);

CREATE TABLE projection_ops_resources (
    resource_id         UUID PRIMARY KEY,
    kind                TEXT NOT NULL CHECK (kind IN ('operating_room', 'bed_space', 'equipment')),
    local_id_namespace  TEXT NOT NULL,
    local_id_value      TEXT NOT NULL,
    display_name        TEXT NOT NULL,
    valid_from          TIMESTAMPTZ NOT NULL,
    registered_by       TEXT NOT NULL,
    journal_sequence    BIGINT NOT NULL REFERENCES journal_events (sequence),
    UNIQUE (local_id_namespace, local_id_value)
);
