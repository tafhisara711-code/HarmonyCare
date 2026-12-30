export const hash = "a3".repeat(32);
export const time = "2026-01-01T13:00:00.000000Z";
const institution = "fixture.example.test";
const token = "8".repeat(64);

const success = (data) => ({ ok: true, data, http: 200, at: time });

export function fixtureSnapshot(count = 4) {
  const resources = Array.from({ length: count }, (_, index) => {
    const sequence = index + 1;
    const id = String(sequence).padStart(5, "0");
    const kind = ["equipment", "bed_space", "operating_room"][index % 3];
    const retracted = index === 1;
    return {
      display_name: "Synthetic resource " + id,
      journal_sequence: sequence,
      kind,
      local_id: { namespace: institution, value: "SYN-" + id },
      registered_at: time,
      registered_by: "fixture-actor",
      resource_id: "00000000-0000-0000-0000-" + String(sequence).padStart(12, "0"),
      retraction: retracted ? {
        journal_sequence: count + 1, reason: "entered_in_error", retracted_at: time, retracted_by: "fixture-actor",
      } : null,
      status: retracted ? "retracted" : "active",
      valid_from: time,
    };
  });
  const sequence = count > 1 ? count + 1 : count;
  return {
    health: success({ status: "ok", database: "reachable", environment: "development", institution_id: institution }),
    journal: success({ institution_id: institution, sequence, hash }),
    registry: success({ as_of_sequence: sequence, resources }),
    headToken: token,
    readAt: time,
  };
}

export function fixtureDenied() {
  const denied = { ok: false, reason: "denied", http: 403, code: "policy.missing_role" };
  return { ...fixtureSnapshot(0), journal: denied, registry: denied, headToken: null };
}

export function fixtureOffline(reason = "offline") {
  return {
    health: { ok: false, reason }, journal: { ok: false, reason },
    registry: null, headToken: null, readAt: time,
  };
}
