# Ward viewer

Open `/layouts/ward`. Search by name or identifier, filter by type and lifecycle, or select a resource to inspect a retraction. Both active and retracted registrations are shown initially.

| Area | Fields on screen |
| --- | --- |
| Registry | `/v0/profiles/hospital/ops/resources` returns `as_of_sequence` and `resources[]` with `resource_id`, `display_name`, `kind`, `local_id`, `status`, `valid_from`, `registered_at`, `registered_by`, `journal_sequence` and nullable `retraction`. Details expose the nested reason, time, actor and sequence. v0 supplies the complete list. The browser applies the filters. |
| Journal status | `/healthz` supplies `status` and `database`. `/v0/journal/head` supplies `institution_id`, `sequence` and `hash`. |
| Capacity board | Fixed synthetic room, bed and equipment examples. v0 has no occupancy, availability or capacity totals. The board uses no resource rows. |

The selected development identity controls the reads. Switching identities clears the previous actor’s resources.
