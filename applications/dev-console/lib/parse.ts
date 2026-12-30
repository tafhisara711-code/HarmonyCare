import { kindLabels, retractionLabels, type Health, type Journal, type Registry, type Resource } from "./contract";

function record(value: unknown): Record<string, unknown> | null {
  return value !== null && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

function sequence(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

function timestamp(value: unknown): value is string {
  return typeof value === "string" &&
    /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,6})?Z$/.test(value) &&
    Number.isFinite(Date.parse(value));
}

function hasKey<T extends object>(map: T, value: unknown): value is keyof T {
  return typeof value === "string" && Object.hasOwn(map, value);
}

export function parseHealth(input: unknown): Health | null {
  const v = record(input);
  if (!v || v.environment !== "development" || typeof v.institution_id !== "string") return null;
  const { status, database, environment, institution_id } = v;
  if ((status === "ok" && database === "reachable") ||
      (status === "degraded" && database === "unreachable")) {
    return { status, database, environment, institution_id };
  }
  return null;
}

export function parseJournal(input: unknown): Journal | null {
  const v = record(input);
  if (!v || typeof v.institution_id !== "string" || !sequence(v.sequence) ||
      typeof v.hash !== "string" || !/^[0-9a-f]{64}$/i.test(v.hash)) return null;
  return { institution_id: v.institution_id, sequence: v.sequence, hash: v.hash };
}

function parseRetraction(input: unknown): NonNullable<Resource["retraction"]> | null {
  const v = record(input);
  if (!v || !sequence(v.journal_sequence) || !hasKey(retractionLabels, v.reason) ||
      !timestamp(v.retracted_at) || typeof v.retracted_by !== "string") return null;
  return {
    journal_sequence: v.journal_sequence,
    reason: v.reason,
    retracted_at: v.retracted_at,
    retracted_by: v.retracted_by,
  };
}

function parseResource(input: unknown): Resource | null {
  const v = record(input);
  const local = record(v?.local_id);
  if (!v || !local || typeof local.namespace !== "string" || typeof local.value !== "string" ||
      typeof v.display_name !== "string" || !sequence(v.journal_sequence) ||
      !hasKey(kindLabels, v.kind) || !timestamp(v.registered_at) ||
      typeof v.registered_by !== "string" || typeof v.resource_id !== "string" ||
      !/^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(v.resource_id) ||
      (v.status !== "active" && v.status !== "retracted") || !timestamp(v.valid_from)) return null;

  const retraction = parseRetraction(v.retraction);
  if (v.status === "active" ? v.retraction !== null : !retraction) return null;
  return {
    display_name: v.display_name,
    journal_sequence: v.journal_sequence,
    kind: v.kind,
    local_id: { namespace: local.namespace, value: local.value },
    registered_at: v.registered_at,
    registered_by: v.registered_by,
    resource_id: v.resource_id,
    retraction,
    status: v.status,
    valid_from: v.valid_from,
  };
}

export function parseRegistry(input: unknown): Registry | null {
  const v = record(input);
  if (!v || !sequence(v.as_of_sequence) || !Array.isArray(v.resources)) return null;
  const resources: Resource[] = [];
  for (const value of v.resources) {
    const resource = parseResource(value);
    if (!resource) return null;
    resources.push(resource);
  }
  return { as_of_sequence: v.as_of_sequence, resources };
}

export function readErrorCode(input: unknown): string | undefined {
  const code = record(record(input)?.error)?.code;
  if (typeof code !== "string") return undefined;
  return /^(?:auth|policy|internal)\.[a-z_]{1,64}$/.test(code) ? code : undefined;
}
