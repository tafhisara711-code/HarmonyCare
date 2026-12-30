"use client";

import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { actors, type Actor, type Health, type Journal, type Read, type Registry, type Snapshot } from "@/lib/contract";

type Successful<T> = Extract<Read<T>, { ok: true }>;
type ConsoleData = {
  snapshot: Snapshot | null;
  priorJournal: Successful<Journal> | null;
  priorRegistry: Successful<Registry> | null;
  lastHealthy: string | null;
  lastRefresh: string | null;
  registryRead: Read<Registry> | null;
  known: string | null;
  registryCurrent: boolean;
};

const empty: ConsoleData = {
  snapshot: null, priorJournal: null, priorRegistry: null, lastHealthy: null,
  lastRefresh: null, registryRead: null, known: null, registryCurrent: false,
};

function accessFailure(read: Read<unknown> | null) {
  return read?.ok === false && (read.reason === "identity" || read.reason === "denied");
}

function merge(previous: ConsoleData, snapshot: Snapshot): ConsoleData {
  const { health, journal, registry, headToken } = snapshot;
  const healthy = health.ok && health.http === 200;
  const changedInstitution = previous.priorJournal &&
    ((journal.ok && journal.data.institution_id !== previous.priorJournal.data.institution_id) ||
      (health.ok && health.data.institution_id !== previous.priorJournal.data.institution_id));
  const retained = changedInstitution ? empty : previous;
  const blocked = accessFailure(journal) || accessFailure(registry);
  const priorJournal = journal.ok ? journal : blocked ? null : retained.priorJournal;
  const priorRegistry = blocked ? null : registry?.ok ? registry : retained.priorRegistry;
  const registryRead = registry ?? retained.registryRead;
  const caughtUp = journal.ok && priorRegistry?.data.as_of_sequence === journal.data.sequence;
  const known = caughtUp && (registry?.ok || (!registry && retained.known === headToken)) ? headToken : null;
  const registryCurrent = healthy && !blocked && known !== null;

  return {
    snapshot, priorJournal, priorRegistry, registryRead, known, registryCurrent,
    lastHealthy: healthy ? health.at : retained.lastHealthy,
    lastRefresh: registryCurrent ? snapshot.readAt : retained.lastRefresh,
  };
}

type ConsoleContext = {
  data: ConsoleData;
  actor: Actor;
  selectActor: (actor: Actor) => void;
  refreshing: boolean;
  refresh: () => void;
};
const Context = createContext<ConsoleContext | null>(null);
const pollInterval = 8000;
function consoleFailure(http?: number): Snapshot {
  const failure = { ok: false, reason: "console", http } as const;
  return { health: failure, journal: failure, registry: null, headToken: null, readAt: new Date().toISOString() };
}

export function ConsoleProvider({ children }: { children: ReactNode }) {
  const [actor, setActor] = useState<Actor>("viewer");
  const [data, setData] = useState(empty);
  const [refreshing, setRefreshing] = useState(true);
  const current = useRef(empty);
  const fetchNow = useRef<(() => void) | null>(null);
  const currentActor = useRef<Actor>("viewer");

  useEffect(() => {
    let active = true;
    let inFlight: AbortController | null = null;
    let timer: number | undefined;
    let authorized = true;

    function schedule() {
      window.clearTimeout(timer);
      if (!document.hidden) timer = window.setTimeout(() => void refresh(), pollInterval);
    }

    async function refresh(force = false) {
      window.clearTimeout(timer);
      if (inFlight && !force) return;
      inFlight?.abort();
      const request = new AbortController();
      inFlight = request;
      if (force || !current.current.snapshot) setRefreshing(true);
      const params = new URLSearchParams({ actor });
      if (!force && current.current.known) params.set("known", current.current.known);
      // Suppress repeated Registry denials while continuing the health and head checks.
      if (!force && !authorized) params.set("known", "0".repeat(64));
      let snapshot: Snapshot;
      try {
        const response = await fetch("/api/console?" + params, {
          cache: "no-store",
          signal: AbortSignal.any([request.signal, AbortSignal.timeout(6500)]),
        });
        snapshot = response.ok ? await response.json() as Snapshot : consoleFailure(response.status);
      } catch {
        snapshot = consoleFailure();
      }
      if (!active || request.signal.aborted || actor !== currentActor.current) return;
      authorized = !accessFailure(snapshot.journal);
      current.current = merge(current.current, snapshot);
      setData(current.current);
      inFlight = null;
      setRefreshing(false);
      schedule();
    }

    function onVisibilityChange() {
      if (document.hidden) window.clearTimeout(timer);
      else void refresh();
    }

    fetchNow.current = () => void refresh(true);
    timer = window.setTimeout(() => void refresh(true), 0);
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      active = false;
      inFlight?.abort();
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisibilityChange);
      fetchNow.current = null;
    };
  }, [actor]);

  const selectActor = useCallback((selection: Actor) => {
    if (!Object.hasOwn(actors, selection) || selection === actor) return;
    currentActor.current = selection;
    current.current = empty;
    setData(empty);
    setRefreshing(true);
    setActor(selection);
  }, [actor]);
  const refresh = useCallback(() => fetchNow.current?.(), []);

  return <Context.Provider value={{ data, actor, selectActor, refreshing, refresh }}>{children}</Context.Provider>;
}

export function useConsole() {
  const context = useContext(Context);
  if (!context) throw new Error("ConsoleProvider missing");
  return context;
}

export function connection(health: Read<Health> | undefined) {
  if (!health) return { label: "Checking connection", tone: "neutral" } as const;
  if (health.ok && health.http === 200) return { label: "API connected", tone: "good" } as const;
  if (health.ok) return { label: "Database unavailable", tone: "warn" } as const;
  if (health.reason === "offline") return { label: "API offline", tone: "bad" } as const;
  if (health.reason === "timeout") return { label: "API timed out", tone: "bad" } as const;
  if (health.reason === "console") return { label: "Backend check unavailable", tone: "bad" } as const;
  return { label: "API response error", tone: "bad" } as const;
}

export function failureMessage(read: Extract<Read<unknown>, { ok: false }>) {
  switch (read.reason) {
    case "offline": return "The local harmonyCare API could not be reached.";
    case "timeout": return "The local harmonyCare API did not respond before the timeout.";
    case "identity": return "The API rejected this development identity. Select another development identity and refresh.";
    case "denied": return "This development actor may not view this data.";
    case "storage": return "The harmonyCare API reported a storage error. Refresh to retry.";
    case "contract": return "The response did not match the documented local harmonyCare API.";
    case "http": return "The harmonyCare API returned an unexpected HTTP status. Refresh to retry.";
    case "console": return "The console could not check the local harmonyCare API. Refresh to retry.";
  }
}
