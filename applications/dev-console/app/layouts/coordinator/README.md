# Operations coordinator

Open `/layouts/coordinator`. Choose **Operations coordinator** under **Development identity** to read as that actor. A fresh browser load uses Ward viewer. The console only issues GET requests for either identity.

| Area | Fields on screen |
| --- | --- |
| Journal status | `/healthz` supplies `status` and `database`. `/v0/journal/head` supplies `institution_id`, `sequence` and `hash`. Expand the shortened hash to read it in full. |
| Registry | `/v0/profiles/hospital/ops/resources` supplies `as_of_sequence` and `resources[]`. Rows show `display_name`, `resource_id`, `kind`, `local_id.value`, `status` and `journal_sequence`. Open a row for `local_id.namespace`, `valid_from`, `registered_at`, `registered_by` and the nested retraction reason, actor, time and sequence. Search, sorting, filters and paging run in the browser. |
| Approval queue | Frontend example only. v0 has no approval queue, proposal or decision fields, or expiry deadline. Propose, Approve and Decline are disabled. The five-minute clock starts on request and can be paused. It uses no API and expires only the example timer. |
