# Administrator

Open `/layouts/administrator`. Administrator is a screen layout. v0 provides coordinator, ward viewer and unassigned development identities. The selector displays the identity actually used for protected reads.

| Area | Fields on screen |
| --- | --- |
| System and Journal | `/healthz` supplies `status`, `database`, `environment` and `institution_id`. `/v0/journal/head` supplies `institution_id`, `sequence` and `hash`. The console records when it receives a response. v0 supplies no independent chain verification attestation. |
| API responses | Endpoint HTTP status and the error envelope’s `error.code`, when returned. The expandable guide explains 401, 403, 503 and an unreachable Rust node. The live panels show the actual result of each check. |
| Registry | `/v0/profiles/hospital/ops/resources` supplies `as_of_sequence` and the full list. Rows use `display_name`, `resource_id`, `kind`, `local_id`, `status` and `journal_sequence`. Details show registration fields, validity and retraction metadata. |
| Audit trail | Fixed synthetic access decisions. v0 exposes no audit read endpoint or audit-record response fields. |
| Journal event list | Fixed sample events and times. v0 exposes the head only. The sample entries have no link to the live sequence or hash. |

Select **Unassigned actor** to see real 403 responses while health remains readable. Select **Ward viewer** to restore permitted reads.
