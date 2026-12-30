-- Classification: SHARED_ENGINEERING
--
-- F-4 (PDR-0004): event schema versions are semantic, major.minor (TPS 7.3
-- R4). The column is a checked copy of the version in the hashed record; the
-- stored canonical bytes of existing events are not touched, so the hash
-- chain is unaffected. Slice-1 integer versions become "<n>.0", matching the
-- upcast that the Journal applies when it reads their legacy envelope.
--
-- ALTER TABLE does not fire the append-only row triggers: no event row is
-- updated as a row, and no event is added or removed.

ALTER TABLE journal_events DROP CONSTRAINT journal_events_schema_version_check;

ALTER TABLE journal_events
    ALTER COLUMN schema_version TYPE TEXT USING (schema_version::text || '.0');

ALTER TABLE journal_events
    ADD CONSTRAINT journal_events_schema_version_semver
    CHECK (schema_version ~ '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$');
