"use client";

import * as Dialog from "@radix-ui/react-dialog";
import { ArrowDown, ArrowUp, ArrowUpDown, Boxes, Search, X } from "lucide-react";
import { useMemo, useState } from "react";
import { kindLabels, retractionLabels, type Resource } from "@/lib/contract";
import { failureMessage, useConsole } from "./console-state";
import { DataNotice } from "./monitor";
import { Badge, Button, Panel } from "./ui";

type SortKey = "display_name" | "kind" | "local_id" | "status" | "journal_sequence";
type Sort = { key: SortKey; direction: "ascending" | "descending" };
const initialSort: Sort = { key: "journal_sequence", direction: "ascending" };
const perPage = 25;
const noRows: Resource[] = [];
const collator = new Intl.Collator("en", { numeric: true, sensitivity: "base" });

function sortableValue(resource: Resource, key: SortKey) {
  if (key === "local_id") return resource.local_id.value;
  if (key === "kind") return kindLabels[resource.kind];
  return String(resource[key]);
}

function ResourceStatus({ status }: { status: Resource["status"] }) {
  return <Badge tone={status === "active" ? "good" : "warn"}>{status === "active" ? "Active" : "Retracted"}</Badge>;
}

function ResourceDialog({ resource }: { resource: Resource }) {
  const { retraction } = resource;
  return (
    <Dialog.Root>
      <Dialog.Trigger asChild><button type="button" className="row-link">{resource.display_name}</button></Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Overlay className="dialog-overlay" />
        <Dialog.Content className="dialog-content">
          <div className="dialog-header">
            <div>
              <Dialog.Title>{resource.display_name}</Dialog.Title>
              <Dialog.Description>Resource registration and lifecycle details.</Dialog.Description>
            </div>
            <Dialog.Close asChild><Button type="button" variant="ghost" aria-label="Close details"><X size={22} aria-hidden="true" /></Button></Dialog.Close>
          </div>
          <ResourceStatus status={resource.status} />
          <dl className="detail-grid dialog-details">
            <div><dt>Resource ID</dt><dd><code>{resource.resource_id}</code></dd></div>
            <div><dt>Resource type</dt><dd>{kindLabels[resource.kind]}</dd></div>
            <div><dt>Local ID</dt><dd><code>{resource.local_id.value}</code></dd></div>
            <div><dt>Local namespace</dt><dd><code>{resource.local_id.namespace}</code></dd></div>
            <div><dt>Valid from</dt><dd><time dateTime={resource.valid_from}>{resource.valid_from}</time></dd></div>
            <div><dt>Registered at</dt><dd><time dateTime={resource.registered_at}>{resource.registered_at}</time></dd></div>
            <div><dt>Registered by</dt><dd>{resource.registered_by}</dd></div>
            <div><dt>Registration sequence</dt><dd>{resource.journal_sequence}</dd></div>
          </dl>
          {retraction && <section className="retraction">
            <h3>Retraction</h3>
            <dl className="detail-grid dialog-details">
              <div><dt>Reason</dt><dd>{retractionLabels[retraction.reason]}</dd></div>
              <div><dt>Retracted at</dt><dd><time dateTime={retraction.retracted_at}>{retraction.retracted_at}</time></dd></div>
              <div><dt>Retracted by</dt><dd>{retraction.retracted_by}</dd></div>
              <div><dt>Retraction sequence</dt><dd>{retraction.journal_sequence}</dd></div>
            </dl>
          </section>}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

const columns: { key: SortKey; label: string }[] = [
  { key: "display_name", label: "Resource" }, { key: "kind", label: "Type" },
  { key: "local_id", label: "Local ID" }, { key: "status", label: "Status" },
  { key: "journal_sequence", label: "Sequence" },
];

export function RegistryView() {
  const { data } = useConsole();
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState("");
  const [status, setStatus] = useState("");
  const [sort, setSort] = useState(initialSort);
  const [page, setPage] = useState(1);
  const registry = data.priorRegistry?.data;
  const resources = registry?.resources ?? noRows;
  const filtered = useMemo(() => {
    const term = query.trim().toLowerCase();
    return resources.filter((row) =>
      (!kind || row.kind === kind) && (!status || row.status === status) &&
      (!term || [row.display_name, row.local_id.value, row.local_id.namespace, row.resource_id]
        .some((text) => text.toLowerCase().includes(term))),
    ).sort((a, b) => {
      const comparison = sort.key === "journal_sequence"
        ? a.journal_sequence - b.journal_sequence
        : collator.compare(sortableValue(a, sort.key), sortableValue(b, sort.key));
      return (sort.direction === "ascending" ? comparison : -comparison) || a.journal_sequence - b.journal_sequence;
    });
  }, [resources, kind, status, query, sort]);

  const pageCount = Math.max(1, Math.ceil(filtered.length / perPage));
  const currentPage = Math.min(page, pageCount);
  const start = (currentPage - 1) * perPage;
  const visible = filtered.slice(start, start + perPage);
  const sourceError = data.registryRead?.ok === false ? data.registryRead :
    data.snapshot?.journal.ok === false ? data.snapshot.journal : null;

  return (
    <div className="stack">
      {sourceError && <DataNotice>{failureMessage(sourceError)}{registry && " Showing the last available registry."}</DataNotice>}
      {registry && !data.registryCurrent && !sourceError && <DataNotice>The displayed registry is stale. The console will retry to match the current Journal head.</DataNotice>}
      <Panel title="Operational resources" icon={<Boxes size={20} aria-hidden="true" />} action={
        registry &&
          <Badge tone={data.registryCurrent ? "neutral" : "warn"}>
            As of sequence {registry.as_of_sequence.toLocaleString("en-US")}{data.registryCurrent ? "" : " · stale"}
          </Badge>
      }>
        <div className="registry-controls">
          <div className="search-field">
            <label htmlFor="resource-search">Search resources</label>
            <div><Search size={17} aria-hidden="true" /><input id="resource-search" type="search" value={query}
              placeholder="Name or identifier" onChange={(event) => { setQuery(event.target.value); setPage(1); }} /></div>
          </div>
          <div>
            <label htmlFor="resource-kind">Resource type</label>
            <select id="resource-kind" value={kind} onChange={(event) => { setKind(event.target.value); setPage(1); }}>
              <option value="">All types</option>
              {Object.entries(kindLabels).map(([value, label]) => <option key={value} value={value}>{label}</option>)}
            </select>
          </div>
          <div>
            <label htmlFor="resource-status">Lifecycle status</label>
            <select id="resource-status" value={status} onChange={(event) => { setStatus(event.target.value); setPage(1); }}>
              <option value="">All statuses</option><option value="active">Active</option><option value="retracted">Retracted</option>
            </select>
          </div>
        </div>
        <div className="table-region" role="region" aria-label="Operational resources table" tabIndex={0}>
          <table>
            <caption className="sr-only">Operational resource registry</caption>
            <thead><tr>{columns.map(({ key, label }) => {
              const direction = sort.key === key ? sort.direction : undefined;
              const Icon = direction === "ascending" ? ArrowUp : direction === "descending" ? ArrowDown : ArrowUpDown;
              return <th key={key} scope="col" aria-sort={direction}>
                <button type="button" onClick={() => {
                  setSort({ key, direction: direction === "ascending" ? "descending" : "ascending" });
                  setPage(1);
                }}>{label}<Icon size={14} aria-hidden="true" /></button>
              </th>;
            })}</tr></thead>
            <tbody>{visible.map((resource) =>
              <tr key={resource.resource_id}>
                <td><ResourceDialog resource={resource} /><code className="resource-id">{resource.resource_id}</code></td>
                <td>{kindLabels[resource.kind]}</td>
                <td><code>{resource.local_id.value}</code></td>
                <td><ResourceStatus status={resource.status} /></td>
                <td className="table-number">{resource.journal_sequence.toLocaleString("en-US")}</td>
              </tr>,
            )}</tbody>
          </table>
        </div>
        {!visible.length && <div className="table-empty" role="status">
          <Boxes size={27} aria-hidden="true" />
          <strong>{!data.snapshot ? "Loading resource registry…" : !registry ? "Registry unavailable" :
            resources.length ? "No resources match your filters" : "No registered resources"}</strong>
          {registry && resources.length > 0 && <Button type="button" onClick={() => { setQuery(""); setKind(""); setStatus(""); setPage(1); }}>Clear filters</Button>}
          {data.snapshot && !registry && <p>Check System status or refresh to try again.</p>}
        </div>}
        {registry && <div className="table-footer">
          <span aria-live="polite">{filtered.length
            ? `${start + 1}–${start + visible.length} of ${filtered.length.toLocaleString("en-US")}`
            : "0"} resources{filtered.length !== resources.length ? ` · ${resources.length.toLocaleString("en-US")} total` : ""}</span>
          {pageCount > 1 && <nav aria-label="Resource pages">
            <Button type="button" disabled={currentPage === 1} onClick={() => setPage(currentPage - 1)}>Previous</Button>
            <span>{currentPage} / {pageCount}</span>
            <Button type="button" disabled={currentPage === pageCount} onClick={() => setPage(currentPage + 1)}>Next</Button>
          </nav>}
        </div>}
      </Panel>
    </div>
  );
}
