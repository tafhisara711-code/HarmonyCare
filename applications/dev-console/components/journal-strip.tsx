"use client";

import { BookOpen } from "lucide-react";
import { connection, failureMessage, useConsole } from "./console-state";
import { Badge, Panel } from "./ui";

export function JournalStrip() {
  const { data } = useConsole();
  const read = data.snapshot?.journal;
  const journal = data.priorJournal?.data;
  const health = data.snapshot?.health;
  const status = connection(health);
  return <Panel title="Journal status" icon={<BookOpen size={19} aria-hidden="true" />}
    action={<span role="status"><Badge tone={status.tone}>{status.label}</Badge></span>}>
    <div className="panel-body">
      <dl className="journal-strip">
        <div><dt>Institution</dt><dd>{journal?.institution_id ?? "—"}</dd></div>
        <div><dt>Sequence</dt><dd>{journal?.sequence.toLocaleString("en-US") ?? "—"}</dd></div>
        <div><dt>Head hash</dt><dd>{journal ? <details><summary><code>{journal.hash.slice(0, 12)}…</code></summary>
          <code className="whole-hash">{journal.hash}</code></details> : "—"}</dd></div>
      </dl>
      <p className="read-note" role="status">{!read ? "Reading Journal head…" : read.ok
        ? "Head reported by the node. Chain verification happens at node startup."
        : [journal && "Stale Journal head.", read.http && `HTTP ${read.http}.`, failureMessage(read)].filter(Boolean).join(" ")}</p>
      {health?.ok && health.http === 503 && <p className="read-note">HTTP 503. Restore the local PostgreSQL connection and refresh.</p>}
      {health?.ok === false && health.reason === "offline" && <p className="read-note">Start the local Rust node, then refresh.</p>}
    </div>
  </Panel>;
}
