import "server-only";

import { createHash } from "node:crypto";
import type { Actor, Read, Snapshot } from "./contract";
import { parseHealth, parseJournal, parseRegistry, readErrorCode } from "./parse";

const backend = "http://127.0.0.1:8080";
const healthPath = "/healthz";
const journalPath = "/v0/journal/head";
const registryPath = "/v0/profiles/hospital/ops/resources";
const developmentLabel = "development; synthetic data only; not for clinical or production use";
const developmentIdentity: Record<Actor, string> = {
  viewer: "synthetic-ward-viewer",
  coordinator: "synthetic-ops-coordinator",
  unassigned: "synthetic-unassigned",
};

type ReadPath = typeof healthPath | typeof journalPath | typeof registryPath;

async function read<T>(
  path: ReadPath,
  parse: (input: unknown) => T | null,
  requestSignal: AbortSignal,
  actor?: Actor,
): Promise<Read<T>> {
  const timeout = AbortSignal.timeout(2500);
  const signal = AbortSignal.any([requestSignal, timeout]);
  let http: number | undefined;
  try {
    const headers = new Headers({ Accept: "application/json" });
    if (actor) headers.set("Authorization", "Bearer dev-actor:" + developmentIdentity[actor]);
    const response = await fetch(backend + path, {
      method: "GET",
      cache: "no-store",
      redirect: "error",
      signal,
      headers,
    });
    http = response.status;
    if (response.headers.get("x-harmonycare-environment") !== developmentLabel) {
      await response.body?.cancel();
      return { ok: false, reason: "contract", http };
    }

    const accepted = http === 200 || (http === 503 && path === healthPath);
    const payload: unknown = await response.json().catch(() => null);
    if (timeout.aborted) return { ok: false, reason: "timeout", http };
    if (!accepted) {
      const code = readErrorCode(payload);
      if (http === 401 || code?.startsWith("auth.")) return { ok: false, reason: "identity", http, code };
      if (http === 403 || code?.startsWith("policy.")) return { ok: false, reason: "denied", http, code };
      if (code === "internal.store_error") return { ok: false, reason: "storage", http, code };
      const reason = http === 404 || http === 405 ? "contract" : "http";
      return { ok: false, reason, http, code };
    }

    const data = parse(payload);
    if (path === healthPath && parseHealth(data)?.status !== (http === 200 ? "ok" : "degraded")) {
      return { ok: false, reason: "contract", http };
    }
    if (data === null) return { ok: false, reason: "contract", http };
    return { ok: true, data, http, at: new Date().toISOString() };
  } catch {
    return { ok: false, reason: timeout.aborted ? "timeout" : "offline", http };
  }
}

export async function getSnapshot(actor: Actor, known: string | null, signal: AbortSignal): Promise<Snapshot> {
  const [health, head] = await Promise.all([
    read(healthPath, parseHealth, signal),
    read(journalPath, parseJournal, signal, actor),
  ]);
  const journal = health.ok && head.ok && health.data.institution_id !== head.data.institution_id
    ? ({ ok: false, reason: "contract", http: head.http } as const)
    : head;
  const headToken = journal.ok
    ? createHash("sha256")
        .update(JSON.stringify([journal.data.institution_id, journal.data.sequence, journal.data.hash]))
        .digest("hex")
    : null;
  const canRead = health.ok && health.http === 200 && health.data.status === "ok";
  const denied = !journal.ok && (journal.reason === "identity" || journal.reason === "denied");
  const needsRegistry = journal.ok ? known !== headToken : denied && known === null;
  const registry = canRead && needsRegistry
    ? await read(registryPath, parseRegistry, signal, actor)
    : null;

  return { health, journal, registry, headToken, readAt: new Date().toISOString() };
}
