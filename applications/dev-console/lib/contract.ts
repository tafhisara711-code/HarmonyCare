export const actors = {
  viewer: "Ward viewer",
  coordinator: "Operations coordinator",
  unassigned: "Unassigned actor",
} as const;

export type Actor = keyof typeof actors;

export const kindLabels = {
  operating_room: "Operating room",
  bed_space: "Bed space",
  equipment: "Equipment",
} as const;

export const retractionLabels = {
  entered_in_error: "Entered in error",
  duplicate_registration: "Duplicate registration",
} as const;

export type Health = {
  status: "ok" | "degraded";
  database: "reachable" | "unreachable";
  environment: "development";
  institution_id: string;
};

export type Journal = {
  institution_id: string;
  sequence: number;
  hash: string;
};

export type Resource = {
  display_name: string;
  journal_sequence: number;
  kind: keyof typeof kindLabels;
  local_id: { namespace: string; value: string };
  registered_at: string;
  registered_by: string;
  resource_id: string;
  retraction: {
    journal_sequence: number;
    reason: keyof typeof retractionLabels;
    retracted_at: string;
    retracted_by: string;
  } | null;
  status: "active" | "retracted";
  valid_from: string;
};

export type Registry = { as_of_sequence: number; resources: Resource[] };

export type FailureReason = "offline" | "timeout" | "contract" | "identity" | "denied" | "storage" | "http" | "console";

export type Read<T> =
  | { ok: true; data: T; http: number; at: string }
  | { ok: false; reason: FailureReason; http?: number; code?: string };

export type Snapshot = {
  health: Read<Health>;
  journal: Read<Journal>;
  registry: Read<Registry> | null;
  headToken: string | null;
  readAt: string;
};
