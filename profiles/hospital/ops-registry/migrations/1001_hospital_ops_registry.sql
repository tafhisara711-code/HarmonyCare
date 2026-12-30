-- Classification: SHARED_ENGINEERING
--
-- NovaOps ops-registry profile (PDR-0004: F-1 and F-2). Profile migrations
-- use versions 1001-1999.
--
-- In slice 1, Core migration 0003 created this registry's projection table
-- inside the Core. Applied migrations are never edited, so this migration
-- moves ownership to the profile instead: it renames the table and its
-- checkpoint into the profile namespace, and adds the retraction lifecycle
-- that makes registration reversible (TPS 9.3). Projection tables are
-- derived data and can be rebuilt from the Journal at any time.

ALTER TABLE projection_ops_resources RENAME TO hospital_ops_resources;
ALTER TABLE hospital_ops_resources RENAME CONSTRAINT projection_ops_resources_pkey TO hospital_ops_resources_pkey;
ALTER TABLE hospital_ops_resources RENAME CONSTRAINT projection_ops_resources_kind_check TO hospital_ops_resources_kind_check;
ALTER TABLE hospital_ops_resources
    RENAME CONSTRAINT projection_ops_resources_journal_sequence_fkey TO hospital_ops_resources_journal_sequence_fkey;

-- A local identifier is unique among active resources only: a retracted
-- registration frees it again.
ALTER TABLE hospital_ops_resources DROP CONSTRAINT projection_ops_resources_local_id_namespace_local_id_value_key;

UPDATE projection_checkpoints
   SET projection = 'profile.hospital.ops.resources'
 WHERE projection = 'ops_resources';

ALTER TABLE hospital_ops_resources
    ADD COLUMN status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'retracted')),
    ADD COLUMN registered_at TIMESTAMPTZ,
    ADD COLUMN retracted_at TIMESTAMPTZ,
    ADD COLUMN retracted_by TEXT,
    ADD COLUMN retraction_reason TEXT,
    ADD COLUMN retracted_at_sequence BIGINT REFERENCES journal_events (sequence);

-- Backfill: a registration's record time comes from its Journal event.
UPDATE hospital_ops_resources r
   SET registered_at = e.record_time
  FROM journal_events e
 WHERE e.sequence = r.journal_sequence;

ALTER TABLE hospital_ops_resources ALTER COLUMN registered_at SET NOT NULL;

ALTER TABLE hospital_ops_resources ADD CONSTRAINT hospital_ops_resources_retraction_consistent CHECK (
    (status = 'active' AND retracted_at IS NULL AND retracted_by IS NULL
        AND retraction_reason IS NULL AND retracted_at_sequence IS NULL)
    OR
    (status = 'retracted' AND retracted_at IS NOT NULL AND retracted_by IS NOT NULL
        AND retraction_reason IS NOT NULL AND retracted_at_sequence IS NOT NULL)
);

CREATE UNIQUE INDEX hospital_ops_resources_active_local_id
    ON hospital_ops_resources (local_id_namespace, local_id_value)
    WHERE status = 'active';
