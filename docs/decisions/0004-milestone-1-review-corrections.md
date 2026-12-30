# PDR-0004: Milestone 1 review corrections

Classification: SHARED_ENGINEERING

| Field | Value |
| :--- | :--- |
| Status | Proposed |
| Date | 2026-11-24 |
| Decision owner | Founder |
| Approval | None yet. The founder directed resolution of review findings F-1, F-2, F-4 and F-10 on 2026-11-24. |
| Scope | Amends PDR-0003: separates the hospital registry from the Core into a profile crate, makes A1 registration reversible, makes schema versions semantic, and sets the citation rule for engineering records. Records the disposition of every finding of the 2026-11-23 review. No new capability beyond what these corrections need. |
| Sources | PDR-0003; `harmonycare-engineering/architecture/core-contracts/CORE_SERVICES.md`; `harmonycare-engineering/integration/event-schemas/EVENT_RULES.md`; TPS §5.1 (P1), §7.3 (R3, R4, R8), §9.3, §13.1, §14.3, §20, Appendix E.2 |

## Context

The engineering review of slice 1 (2026-11-23) found no high-severity contradiction with the TPS. It did find:

- two medium findings: profile content inside the Core (F-1), and A1 claimed without a compensating action (F-2);
- one known open decision: where audit records live (F-3);
- lower findings and process issues (F-4 to F-12).

The founder directed the resolution of F-1, F-2, F-4 and F-10 before Milestone 1 closes, and a documented disposition for the rest.

## Decision (proposed)

### F-1: profile separation

| Crate | Path | Holds |
| :--- | :--- | :--- |
| `harmonycare-domain` | `core/domain` | Core only: K1 Journal, K3 policy, K4 identity, K5 engine, namespaced names. No profile concept. |
| `harmonycare-runtime` | `core/runtime` | Core runtime library: storage, K5 orchestration, projection machinery, audit, API, and the profile seam. No binary. |
| `harmonycare-hospital-ops-registry` | `profiles/hospital/ops-registry` | The NovaOps ops-registry profile (TPS §14.3): model, commands, events, projection, migrations, default K3 rules, read route. |
| `harmonycare-node` | `node` | Process assembly: compiled-in profiles, synthetic development actors, the `harmonycare-node` binary, end-to-end tests. |

- **The seam:** `harmonycare_runtime::profile::Profile`. It contributes what TPS §13.1 lists for a profile, limited to what this slice uses: command specifications, decoding and decisions on K5; projections; migrations; a role catalogue and default K3 rules; and read routes. The Core dispatches through the seam and never names a profile type.
- **Namespaces (TPS §7.3 R3):** every command, query, event, role and projection name is namespaced (`core.`, `profile.<p>.`, `jurisdiction.<j>.`, `institution.<i>.`).
  - The engine refuses a catalogue with an unnamespaced name.
  - It refuses an event outside the emitting profile's namespace.
  - The development identity adapter refuses unnamespaced roles.
- **Migrations:** one ordered history. The Core uses versions below 1000; the hospital ops-registry uses 1001 to 1999. Migration 1001 takes ownership of the table that Core migration 0003 created in slice 1, because applied migrations are never edited.
- **Wire changes:** these replace provisional `v0` names; no client depended on them.

  | Slice 1 | Milestone 1 |
  | :--- | :--- |
  | `ops.resource.register` | `profile.hospital.ops.resource.register` |
  | `ops.resource.registered` | `profile.hospital.ops.resource.registered` (the old name is still read from slice-1 events) |
  | `ops.resource.list`, `GET /v0/ops/resources` | `profile.hospital.ops.resource.list`, `GET /v0/profiles/hospital/ops/resources` |
  | `journal.head.read` | `core.journal.head.read` |
  | roles `ops.registry.editor` / `.viewer` | `profile.hospital.ops.registry.editor` / `.viewer`, plus `core.journal.reader` |
  | binary `harmonycare-core`, `rebuild-projection` | binary `harmonycare-node`, `rebuild-projections` |

- **Still open:** profiles are compiled in. TPS §5.6 and §13.1 describe them as signed K11 packages admitted by institution policy (OD-017).

### F-2: A1 reversibility

- A command specification declares its compensating command and reversibility window. `validate_catalogue` refuses, at startup, any A1 or A3 command without a declared, resolvable compensation and a non-empty window (TPS §9.3).
- `profile.hospital.ops.resource.register` (A1) is compensated by `profile.hospital.ops.resource.retract` (A1).
  - A retraction is a successor event (TPS §7.3 R8) that references the registration's Journal sequence.
  - The retracted resource stays visible with status `retracted`, and its local identifier is free again, so registering and then retracting leaves the registry as it was.
  - Retraction is compensated by registering again.
- The window runs from the registration's record time and is half-open: `[registered_at, registered_at + window)`. A clock that went backwards fails closed.
- The default window is 24 hours. It is a configurable engineering placeholder, not a TPS value; the institution sets the real one.
- **Not built:** an institution-configurable reversible set. The profile's default K3 rules stand in for it in development.

### F-4: semantic schema versions

- Event schema versions are `major.minor`, encoded as the string `"1.0"` (TPS §7.3 R4).
- The envelope format is `harmonycare.journal.event/1.0-provisional`.
- A reader accepts the same major version up to two minor versions older (§7.3 R4).
- Slice-1 events in `harmonycare.journal.event/0-provisional` (integer versions) are **upcast on read**: integer `n` becomes `n.0`. Their stored bytes, and so the hash chain, never change.
- Core migration 0004 converts the checked-copy column, and verification compares the column with the upcast value. An end-to-end test upgrades a slice-1 database and verifies, projects and extends it.

### F-10: citing the TPS

`docs/decisions/README.md` rule 2 now lets engineering records cite the canonical TPS by section, table, figure or identifier, and never copy or closely paraphrase its content. Notation may be restated where an implementation must match it exactly. The three verbatim phrases found by the review were reworded.

## Disposition of every finding

| ID | Finding (summary) | Disposition | Blocks Milestone 1? |
| :--- | :--- | :--- | :--- |
| F-1 | Hospital-profile content inside the Core | **Resolved** (above). Packaging as K11 profiles remains open (OD-017). | No |
| F-2 | A1 without compensation or reversibility window | **Resolved** (above) | No |
| F-3 | Audit records outside the Journal | **Open:** OD-014. Accepted for development with synthetic data. | No; blocks audit conformance (WP-04) |
| F-4 | Integer schema versions | **Resolved** (above) | No |
| F-5 | Hash chain covers plaintext; erasure needs ciphertext | **Open:** OD-013. Guard: labels admit only non-personal, synthetic data. | No; blocks any personal data |
| F-6 | `LocalIdentifier` lacks assurance (R10) | **Open, low.** Add it when identifiers cross a boundary. | No |
| F-7 | `kind` not bound to a value set (R6) | **Open, low.** With the frozen profile ontology (WP-03). | No |
| F-8 | Specified Core v1 elements absent: signatures, per-subject encryption, outbox, bitemporal queries, checkpoints, obligations, lawful basis, OpenAPI description, TLS 1.3, export | **Open; documented** in PDR-0003, `core/README.md` and the API reference. | No; each blocks some later increment |
| F-9 | Layout differs from Appendix E.2 | **Resolved:** profile code is now under `profiles/` as E.2 suggests. The Core keeps two crates (OD-004). | No |
| F-10 | Citation rule conflicted with TPS traceability | **Resolved** (above) | No |
| F-11 | K2 and K4 used without an admitted K1-K12 inventory | **Open:** OD-002. Admission belongs in `harmonycare-engineering`. | No |
| F-12 | §9.3 window written closed, §20 intervals half-open | **Open:** a WP-06 design question. F-2 uses the half-open reading, consistently. | No |

## Consequences

- Adding a profile no longer touches the Core. A profile cannot emit Core events or another profile's events.
- The `harmonycare_dev` database written by slice 1 upgrades in place (verified: migrations 0004 and 1001 applied, legacy chain verified, projection moved).
- `Cargo.lock` gained only the two new workspace members. No external dependency was added or changed.
- Tests: 68 pass, against 48 before. All 17 slice-1 end-to-end tests are kept, renamed to the new wire names.

## Alternatives considered

- **Keep the registry in the Core and namespace it only.** Rejected: TPS §13.1 says a profile never forks the Core, and a Core containing hospital types forks it in effect.
- **Edit migration 0003 instead of adding 1001.** Rejected: applied migrations must not change, and `harmonycare_dev` already applied it.
- **Reclassify registration as A2.** Rejected: A2 needs approval events (WP-06), so registration could not run at all. A declared compensation meets §9.3 at A1.
- **Rewrite slice-1 events into the new envelope.** Rejected: the Journal is append-only and the hash chain covers stored bytes. Upcasting on read is the R4 mechanism.
