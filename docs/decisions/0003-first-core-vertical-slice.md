# PDR-0003: First harmonyCare Core vertical slice (development only)

Classification: SHARED_ENGINEERING

| Field | Value |
| :--- | :--- |
| Status | Proposed; amended by [PDR-0004](0004-milestone-1-review-corrections.md) (crate layout, namespaced names, A1 compensation, semantic schema versions). This record keeps the slice-1 names for history; current names are in PDR-0004. |
| Date | 2026-11-23 |
| Decision owner | Founder |
| Approval | None yet. The founder directed the slice and its acceptance criteria in the engineering handoff of 2026-11-23. The details recorded here (crate layout, dependencies, storage layout and provisional interfaces) await founder acceptance. |
| Scope | One development-only vertical slice of harmonyCare Core: a non-clinical command travels from a local HTTP API through identification, policy and the execution engine into the Journal on PostgreSQL, and back out through a query projection. Excludes every admitted contract, every cross-institution mechanism (K8), production identity and policy, signatures, encryption, K9, K11, and harmonyCare OS. |
| Sources | `harmonycare-engineering/architecture/core-contracts/CORE_SERVICES.md`; `harmonycare-engineering/architecture/invariants/SOVEREIGNTY_INVARIANTS.md` (S1-S8); `harmonycare-engineering/integration/api-contracts/CONTRACT_MODEL.md`; `harmonycare-engineering/integration/api-contracts/AUTHORIZATION.md`; `harmonycare-engineering/integration/event-schemas/EVENT_RULES.md`; open decisions OD-001, OD-004, OD-005, OD-008, OD-011; TPS section identifiers as cited in admitted documents |

## Context

OD-001 blocked all implementation until the founder chose a first slice. On 2026-11-23 the founder directed one: a minimal, vertically integrated Core in which a locally identified test actor submits a non-clinical operational command, policy permits or denies it, the execution engine validates and processes it, the Journal records it transactionally in PostgreSQL, and an API returns the resulting queryable state. The founder set eight acceptance criteria (A1 to A8 below) and required development-only adapters that fail closed wherever identity or policy is incomplete.

OD-001 described the single-institution Journal write path (K5 to K1) as a candidate and noted that it needs an event-envelope decision first, because field-level schemas are absent by design (`EVENT_RULES.md`). That gap remains. This record therefore defines every interface in the slice as **provisional and platform-internal**: it is not a contract, it is versioned `v0`, and it is replaced by admitted contracts when they exist (OD-013, OD-015).

What is unknown: the policy engine (DG-POL-01), the event envelope, canonical encoding and signature profile, per-subject encryption and key management, the error vocabulary, transport bindings, the audit system of record (OD-014), and the approval mechanism for A2 actions.

## Decision (proposed)

### 1. The slice

The command is `ops.resource.register`. It registers a synthetic room, bed space or item of equipment in the institution's operational resource registry. That registry is the hospital profile's ops-registry, which holds RESOURCE instances owned by the hospital (TPS §14.3, §7.2). Registering a resource is operational and leaves every patient's care exactly as it was, so the command is action class A1 (TPS §9.3); PDR-0004 adds the compensating action that A1 also requires. It handles no personal data.

### 2. Acceptance criteria and evidence

| ID | Criterion (founder directive) | Test or check that exercises it |
| :--- | :--- | :--- |
| A1 | A locally identified test actor submits a non-clinical operational command | `an_accepted_command_is_journaled_projected_and_queryable` |
| A2 | The policy layer permits or denies the command | `commands_denied_by_policy_change_nothing_and_are_audited`; `policy::tests::*` |
| A3 | The execution engine validates and processes permitted commands | `invalid_commands_change_nothing_and_are_audited`; `a_failed_precondition_changes_nothing_and_does_not_consume_the_command_id`; `engine::tests::*`; `model::tests::*` |
| A4 | The Journal records events transactionally | `a_failed_transaction_leaves_no_partial_state`; `concurrent_commands_form_a_gapless_verified_chain`; `append_only_tables_refuse_updates_and_deletes` |
| A5 | The system produces a queryable projection | `the_projection_is_rebuilt_identically_from_the_journal`; projection equals an in-memory fold in `concurrent_commands_form_a_gapless_verified_chain` |
| A6 | An API returns the resulting state | `an_accepted_command_is_journaled_projected_and_queryable` |
| A7 | Restarting the service does not lose committed events | `committed_events_survive_a_restart`; a manual process restart against `harmonycare_dev` |
| A8 | Unauthorized or invalid commands do not change institutional state | `requests_without_an_identified_actor_change_nothing`; the denied, invalid and precondition tests above |

Idempotency (`a_retried_command_takes_effect_once`, `concurrent_retries_take_effect_once`, `a_reused_command_id_with_different_content_is_refused`), tamper detection (`tampering_is_detected_and_blocks_startup`), S1 (`a_journal_owned_by_another_institution_is_refused`) and fail-closed startup (`the_production_environment_cannot_start`) are tested as well.

Passing these tests is engineering evidence only. It changes no Evidence Register status and does not satisfy the I-0 exit criteria or H-REL-01, which requires partition drills.

### 3. Requirement traceability

| Requirement | Source | Where |
| :--- | :--- | :--- |
| Every write goes through K5 to the Journal; queries are served from projections | TPS §8.3 (Figure 8.1), §9.1 | `core/runtime/src/execution.rs`, `query.rs` |
| Journal is append-only, hash-chained `h_n = H(h_{n-1} \|\| enc(e_n))`, SHA-256, on PostgreSQL | TPS §5.2 K1, §20, §21.1, §8.6; `CORE_SERVICES.md` | `core/domain/src/journal.rs`; `core/runtime/src/journal.rs`; migration 0001 |
| State is a fold over the Journal; projections can be rebuilt | TPS §21.1 | `core/domain/src/model.rs` (`RegistryState`); `core/runtime/src/projection.rs` |
| A command is accepted only if its preconditions and invariants hold | TPS §21.1 | `RegisterResource::validate`, `RegisterResource::decide` |
| Every command carries a client-generated idempotency key; duplicates have no further effect | TPS §9.4, §21.1; `CONTRACT_MODEL.md` | `command_receipts` table; request fingerprint |
| Events carry type, subject, schema version, valid and record time, provenance and policy labels | TPS §7.2, §7.3 R4, R8, R9, R11, §21.1; `EVENT_RULES.md` | `JournalEvent` |
| Action classes A0-A5; A2 and above need human approval | TPS §9.3; NN3 | `ActionClass`, `approval_gate` (A2-A5 refused: no approval mechanism yet) |
| K3 decides access, deny by default; every read and write is audited | TPS §5.2 K3, §10.4, Appendix E WP-04; `AUTHORIZATION.md` | `core/domain/src/policy.rs`; `core/runtime/src/audit.rs` |
| Only an institution writes its Journal | S1; TPS §5.1 P2 | `journal_head.institution_id`; startup refuses a mismatch |
| Actor-aware interfaces | TPS NN10, §10.2 | `Actor` (kind, roles, assurance) in every request and in provenance |
| Observability stays local | TPS §34.5, K12 | `core/runtime/src/telemetry.rs` |
| Demonstrations label what is working, simulated or planned; synthetic data are labelled | TPS Appendix E.1; `AGENTS.md`; OD-011 | `x-harmonycare-environment` response header; `data_origin: synthetic` label; `synthetic-` actor names; `example.org` identifiers |

### 4. Workspace and crates (OD-004, proposed)

A Cargo workspace at the repository root, with two crates. It is a modular monolith: one process, one database, one institution.

| Crate | Path | Holds | Must not depend on |
| :--- | :--- | :--- | :--- |
| `harmonycare-domain` | `core/domain` | K1, K2, K3, K4 and K5 domain logic: types, validation, decisions, canonical encoding, hash chain, development-only adapters | I/O, clocks, randomness, transport, persistence |
| `harmonycare-runtime` | `core/runtime` | PostgreSQL storage, K5 orchestration, queries, audit, HTTP API, configuration, telemetry, and the `harmonycare-core` binary | (none beyond the table in section 5) |

Modules are named after the TPS service they serve. A module becomes its own crate only when a later slice needs the boundary.

### 5. Dependencies (OD-005, proposed)

| Crate | Used for | Why this one |
| :--- | :--- | :--- |
| `tokio` | Async runtime | The runtime `axum` and `sqlx` are built on; widely reviewed |
| `axum` (default features off) | Local HTTP API | Thin layer over `hyper`; no runtime of its own; needed for the API gateway of TPS Figure 8.1 |
| `sqlx` 0.9 (Postgres, migrate; no TLS, no SQLite or MySQL) | PostgreSQL access and embedded migrations | One crate for the pool, transactions and versioned migrations. Queries are checked at run time, so builds need no database |
| `serde`, `serde_json` | Encoding | Standard; canonical JSON is built on it |
| `sha2` | SHA-256 for the hash chain and fingerprints | TPS §20 fixes SHA-256; pure Rust |
| `uuid`, `chrono` | Identifiers and bitemporal timestamps | Standard; supported by `sqlx` |
| `thiserror` | Typed errors | Derive only; no runtime cost |
| `tracing`, `tracing-subscriber` | K12 structured logs | Standard; local output only |
| `proptest`, `tower` (tests only) | Property tests (Appendix E.4); in-process HTTP tests | Test-only |

The toolchain is pinned to Rust 1.100.0 in `rust-toolchain.toml`, and `Cargo.lock` is kept. Dependency admission criteria, vendoring for offline builds, SBOM generation and signing (S8, NN11) remain open under OD-005.

### 6. Storage layout (proposed)

| Migration | Tables | Rules |
| :--- | :--- | :--- |
| `0001_journal.sql` | `journal_head` (one row: owning institution, last sequence, last hash); `journal_events` | Appends lock `journal_head`, so sequences are gapless and the chain is linear. Triggers refuse UPDATE, DELETE and TRUNCATE. `canonical` holds the exact hashed bytes; other columns are checked copies. |
| `0002_execution_records.sql` | `command_receipts`; `audit_records` | Append-only triggers. A receipt is written in the same transaction as its events. |
| `0003_projection_ops_resources.sql` | `projection_checkpoints`; `projection_ops_resources` | Derived data, updated in the same transaction as the append, and rebuildable from the Journal. |

### 7. Provisional interfaces

None of the following is a contract. Each is marked provisional in code and is replaced by the admitted contract once one exists.

- **HTTP API** (`v0`, loopback only): `GET /healthz`, `POST /v0/commands`, `GET /v0/ops/resources`, `GET /v0/journal/head`. Errors use `{"error": {"code", "message"}}` (OD-015).
- **Command envelope:** `{command_id, type, body}`; `command_id` is a client-generated UUID and is the idempotency key.
- **Event encoding:** JSON with a fixed field order and recursively sorted object keys, marked `"format": "harmonycare.journal.event/0-provisional"`. There is no signature and no per-subject encryption (OD-013).
- **Codes:** `auth.*`, `policy.*`, `command.*`, `precondition.*`, `engine.*`, `request.*`, `internal.*` (OD-008, OD-015).
- **Roles:** `ops.registry.editor`, `ops.registry.viewer`.

### 8. Development-only adapters

- `DevIdentityAdapter` (K4) identifies one of three synthetic actors from `Authorization: Bearer dev-actor:<id>`. It checks no secret, so it identifies but does not authenticate. Its assurance level is recorded as `development_unverified`, never AL1-AL5.
- `DevRolePolicy` (K3) is a static, deny-by-default role table. It is not DG-POL-01.
- Both refuse to construct unless `HARMONYCARE_ENV=development`. Configuration refuses `production` outright and refuses any non-loopback bind address. No production adapter exists, so no non-development configuration can start.

### 9. Development environment

On the founder's Windows workstation, Smart App Control is in enforcement mode. It blocks the unsigned build-script executables that cargo compiles (OS error 4551), so native Windows builds fail. Builds and tests therefore run in the WSL Ubuntu distribution with the same pinned toolchain, through `infrastructure/dev/harmonycare-dev.ps1`. The script reads the database password from the local container at run time and never stores it (OD-016).

## Consequences

- The Journal write path, idempotency, transactional integrity, tamper detection and S1 ownership now have executable tests that later slices must keep passing.
- Admitted contracts will require migrations or upcasters for the provisional encoding and tables. The `format` marker and schema versions exist for that purpose.
- Personal data must not enter this slice: payloads are not encrypted per subject, and erasure (TPS §10.6, §32.6) is not possible.
- A2 actions cannot execute until approval events (Appendix E WP-06) exist. The gate fails closed.
- Follow-up records: OD-013 to OD-016.

## Alternatives considered

- **Separate services per K-service.** Rejected: one institution on one node needs no network boundaries yet, and TPS §5.2 describes services, not deployment units.
- **One crate.** Rejected: OD-004 recommends a domain crate with no I/O, which keeps decisions deterministic and replayable (TPS §9.5).
- **`tokio-postgres` with a separate migration tool.** Viable, but needs more crates for the same function.
- **Audit records as Journal events.** Closer to TPS Table 5.3, but it would make a refused command append to the Journal, against criterion A8 as literally stated. Deferred to OD-014.
- **Shared-secret development tokens.** They would look like credentials in the repository and imply a strength the adapter does not have. Rejected in favour of explicit, labelled identity assertion bound to loopback.
