"use client";

import Link from "next/link";
import { Activity, BookOpen, Boxes, Building2, CircleAlert, Clock3, Database, Fingerprint, ShieldCheck } from "lucide-react";
import { actors, type Actor, type Read } from "@/lib/contract";
import { connection, failureMessage, useConsole } from "./console-state";
import { Badge, Button, Panel } from "./ui";

const dateTime = new Intl.DateTimeFormat("en-GB", {
  day: "2-digit", month: "short", year: "numeric",
  hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23", timeZone: "UTC",
});

export function UtcTime({ value }: { value: string | null }) {
  return value ? <time dateTime={value}>{dateTime.format(new Date(value))} UTC</time> : <span>—</span>;
}

export function DataNotice({ children }: { children: React.ReactNode }) {
  return <div className="data-notice" role="status"><CircleAlert size={18} aria-hidden="true" /><div>{children}</div></div>;
}

function AvailabilityNotice() {
  const { data } = useConsole();
  const health = data.snapshot?.health;
  if (!health || (health.ok && health.http === 200)) return null;
  if (health.ok) return <DataNotice>PostgreSQL is unreachable. Any retained results are marked stale.</DataNotice>;
  if (health.reason === "offline" || health.reason === "timeout") {
    return <DataNotice>
      <strong>{failureMessage(health)}</strong>
      <p>Start the harmonyCare Rust node and its synthetic PostgreSQL container, then refresh. See <Link href="/system">System status</Link> for details.</p>
    </DataNotice>;
  }
  return <DataNotice>{failureMessage(health)}</DataNotice>;
}

function ReadStatus({ read, historical }: { read?: Read<unknown> | null; historical?: boolean }) {
  if (!read) return <Badge tone="neutral">Awaiting read</Badge>;
  if (read.ok) return <Badge tone={historical || read.http !== 200 ? "warn" : "good"}>{historical && "Last "}HTTP {read.http}</Badge>;
  if (read.reason === "console") return <Badge tone="warn">Check unavailable</Badge>;
  return <Badge tone={read.reason === "denied" || read.reason === "identity" ? "warn" : "bad"}>
    {read.http ? `HTTP ${read.http}` : read.reason === "timeout" ? "Timed out" : "No response"}
  </Badge>;
}

function EndpointRows({ detailed = false }: { detailed?: boolean }) {
  const { data } = useConsole();
  const rows = [
    { name: "Backend health", path: "/healthz", read: data.snapshot?.health },
    { name: "Journal head", path: "/v0/journal/head", read: data.snapshot?.journal },
    { name: "Resource registry", path: "/v0/profiles/hospital/ops/resources", read: data.registryRead },
  ];
  return <ul className="endpoint-list">
    {rows.map(({ name, path, read }) => (
      <li key={path}>
        <div>
          <strong>{name}</strong>
          {detailed && <code className="endpoint-path">GET {path}</code>}
          {detailed && read?.ok === false && <p className="endpoint-error">
            {failureMessage(read)}{read.code && <> <code>{read.code}</code></>}
            {read.reason === "console" && read.http && <> Console HTTP {read.http}.</>}
          </p>}
          {detailed && read?.ok && <p className="endpoint-error">Last response <UtcTime value={read.at} /></p>}
        </div>
        <ReadStatus read={read} historical={path.endsWith("/resources") && !data.registryCurrent} />
      </li>
    ))}
  </ul>;
}

function Stat({ label, number, detail, icon, loading }:
  { label: string; number?: number; detail: React.ReactNode; icon: React.ReactNode; loading: boolean }) {
  return (
    <section className="stat">
      <div className="stat-top"><h2>{label}</h2><span className="icon-tile">{icon}</span></div>
      <div className="stat-number">{loading ? <span className="skeleton skeleton-number" aria-label="Loading" /> : number?.toLocaleString("en-US") ?? "—"}</div>
      <p>{detail}</p>
    </section>
  );
}

export function Overview() {
  const { data } = useConsole();
  const health = data.snapshot?.health;
  const status = connection(health);
  const institution = health?.ok ? health.data.institution_id : data.priorJournal?.data.institution_id;
  const journal = data.priorJournal?.data;
  const registry = data.priorRegistry?.data;
  const journalCurrent = data.snapshot?.journal.ok;
  return (
    <div className="stack">
      <AvailabilityNotice />
      <section className="institution-hero" aria-label="Institution and backend connection">
        <div className="hero-main">
          <span className="hero-label"><Building2 size={18} aria-hidden="true" />Institution</span>
          <h2>{institution ?? (data.snapshot ? "Institution unavailable" : "Connecting to harmonyCare…")}</h2>
          <div className="hero-status" role="status">
            <Badge tone={status.tone}>{status.label}</Badge>
            {health?.ok && <span><Database size={15} aria-hidden="true" />PostgreSQL {health.data.database}</span>}
          </div>
        </div>
        <div className="hero-time">
          <span><Clock3 size={17} aria-hidden="true" />Last successful data refresh</span>
          <strong><UtcTime value={data.lastRefresh} /></strong>
          <small>Tracked by the console</small>
        </div>
      </section>
      <div className="two-columns">
        <Stat label="Registered resources" number={registry?.resources.length} loading={!data.snapshot}
          icon={<Boxes size={20} aria-hidden="true" />} detail={
            registry ? (data.registryCurrent ? "Count from the registry · includes retracted" : "Stale registry count") : "Count from the resource registry"
          } />
        <Stat label="Journal sequence" number={journal?.sequence} loading={!data.snapshot}
          icon={<BookOpen size={20} aria-hidden="true" />} detail={journal && !journalCurrent ? "Stale Journal head" : "Sequence reported by the backend"} />
      </div>
      <div className="two-columns">
        <Panel title="Journal head" icon={<Fingerprint size={20} aria-hidden="true" />}
          action={<Button asChild variant="ghost"><Link href="/journal" prefetch={false}>View Journal</Link></Button>}>
          <div className="panel-body hash-summary">
            <p>Head hash{journal && !journalCurrent ? " · stale" : ""}</p>
            <code>{journal ? journal.hash.slice(0, 12) + "…" : "—"}</code>
            {data.snapshot?.journal.ok === false && <p>{failureMessage(data.snapshot.journal)}</p>}
          </div>
        </Panel>
        <Panel title="API responses" icon={<Activity size={20} aria-hidden="true" />}
          action={<Button asChild variant="ghost"><Link href="/system" prefetch={false}>View status</Link></Button>}>
          <EndpointRows />
        </Panel>
      </div>
    </div>
  );
}

export function JournalMonitor() {
  const { data } = useConsole();
  const read = data.snapshot?.journal;
  const journal = data.priorJournal?.data;
  return (
    <div className="stack">
      <AvailabilityNotice />
      {read?.ok === false && <DataNotice>{failureMessage(read)}{journal && " The values below are stale."}</DataNotice>}
      <Panel title="Journal head" icon={<BookOpen size={20} aria-hidden="true" />}
        action={<Badge tone={read?.ok ? "good" : journal ? "warn" : "neutral"}>{read?.ok ? "Current" : journal ? "Stale" : data.snapshot ? "Unavailable" : "Loading"}</Badge>}>
        <div className="panel-body">
          <dl className="detail-grid">
            <div><dt>Institution</dt><dd>{journal?.institution_id ?? "—"}</dd></div>
            <div><dt>Sequence</dt><dd className="detail-number">{journal?.sequence.toLocaleString("en-US") ?? "—"}</dd></div>
            <div><dt>Last head received</dt><dd><UtcTime value={data.priorJournal?.at ?? null} /></dd></div>
          </dl>
          <div className="hash-field"><span>Head hash</span><code>{journal?.hash ?? "—"}</code></div>
        </div>
      </Panel>
      <Panel title="Chain verification" icon={<ShieldCheck size={20} aria-hidden="true" />}>
        <div className="panel-body stack-compact">
          <Badge tone={read?.ok ? "good" : "neutral"}>
            {read?.ok ? "Node startup verification inferred" : "Current verification status unavailable"}
          </Badge>
          <p>The Rust node verifies its Journal chain before accepting requests. The console displays the head returned by the node and does not verify the chain independently.</p>
        </div>
      </Panel>
    </div>
  );
}

export function DevelopmentIdentity() {
  const { actor, selectActor } = useConsole();
  return <div className="actor-form">
    <label htmlFor="actor">Development identity</label>
    <select id="actor" value={actor} onChange={(event) => selectActor(event.target.value as Actor)}>
      {Object.entries(actors).map(([key, label]) => <option value={key} key={key}>{label}</option>)}
    </select>
  </div>;
}

export function SystemStatus({ showIdentity = true }: { showIdentity?: boolean }) {
  const { data } = useConsole();
  const health = data.snapshot?.health;
  const status = connection(health);
  return (
    <div className="stack">
      <AvailabilityNotice />
      <Panel title="Local backend" icon={<Activity size={20} aria-hidden="true" />}
        action={<span role="status"><Badge tone={status.tone}>{status.label}</Badge></span>}>
        <div className="panel-body">
          <dl className="detail-grid">
            <div><dt>Environment</dt><dd>{health?.ok ? "Development (API)" : "Development (console)"}</dd></div>
            <div><dt>PostgreSQL</dt><dd>{health?.ok ? health.data.database === "reachable" ? "Reachable" : "Unreachable" : "Unknown"}</dd></div>
            <div><dt>Last successful connection</dt><dd><UtcTime value={data.lastHealthy} /><small>Tracked by the console</small></dd></div>
          </dl>
          {health && (!health.ok || health.http !== 200) && <div className="startup-hint">
            <strong>Start the local backend from the platform checkout in PowerShell</strong>
            <pre>{"podman start harmonycare-postgres\npowershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 serve"}</pre>
          </div>}
        </div>
      </Panel>
      <Panel title="API responses" icon={<Database size={20} aria-hidden="true" />}><EndpointRows detailed /></Panel>
      {showIdentity && <Panel title="Local API reads" icon={<ShieldCheck size={20} aria-hidden="true" />}>
        <div className="panel-body"><DevelopmentIdentity /></div>
      </Panel>}
    </div>
  );
}
