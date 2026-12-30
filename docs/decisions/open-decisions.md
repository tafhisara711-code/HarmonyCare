# Open Engineering Decisions

Classification: SHARED_ENGINEERING

This register lists the decisions that must be made before the work they block can start. An entry records what is missing and who can resolve it. It does not resolve anything. A recommendation is labelled **Proposed** and has no effect until the resolving authority accepts it.

When approved sources do not cover a mechanic, add an entry here and stop at that boundary (`AGENTS.md`, "Authority and source order" and "When to stop"). Do not delete entries. Each entry has one of three statuses:

- **Open:** inputs are missing, or no option is recommended yet.
- **Proposed:** a recommendation awaits the resolving authority.
- **Resolved:** the entry cites the accepted record or the admitted document that resolved it.

| ID | Decision needed | Blocks | Resolving authority | Status |
| :--- | :--- | :--- | :--- | :--- |
| OD-001 | First implementation slice, with requirement IDs and acceptance criteria | All implementation | Founder | Proposed (PDR-0003) |
| OD-002 | Shared K1-K12 service inventory | Core component boundaries | Founder, in `harmonycare-engineering` | Open |
| OD-003 | Implementation-facing metadata for shared contracts | Contract artifacts and implementations | Founder, with contract owners | Open |
| OD-004 | Core workspace, crate boundaries, storage layout, and service language | Any crate in `core/` | Founder, with Core Runtime | Proposed (PDR-0003, PDR-0004) |
| OD-005 | Rust toolchain, dependency, and offline-build policy | Any crate | Founder, with Core Runtime and Quality & Validation | Proposed |
| OD-006 | harmonyCare OS base inputs and qualification criteria | Any image definition in `os/` | Founder, with OS Engineering | Open |
| OD-007 | harmonyCare Shell contracts | Any UI in `shell/` | Founder, with OS Engineering and Healthcare Applications | Open |
| OD-008 | Shared-contract mechanics tracked in `harmonycare-engineering` | Messaging, policy, and boundary-mapping code | Owners named in `harmonycare-engineering` | Open |
| OD-009 | Continuous-integration environment and review gates | Enforcement that cannot be bypassed locally; adding contributors | Founder | Proposed |
| OD-010 | Component ownership map | Owner identification and review rules | Founder | Open |
| OD-011 | Synthetic test-data labelling convention | The first test fixture | Founder, with Quality & Validation | Proposed |
| OD-012 | Record of compatible pairs for coordinated changes | The first coordinated contract change | Founder | Proposed |
| OD-013 | Journal event envelope, canonical encoding, signature, and per-subject encryption | Event consumers outside this repository; K9 checkpoints; any personal data in the Journal | Founder, with Core Runtime and Security & Identity, in `harmonycare-engineering` | Open |
| OD-014 | System of record for audit records | Audit conformance (K3, WP-04); K9 integration | Founder, with Security & Identity | Open |
| OD-015 | Core command and query API binding | Any client of the Core API other than tests | Founder, with contract owners, in `harmonycare-engineering` | Open |
| OD-016 | Supported developer environments and build hosts | Onboarding contributors; native Windows builds | Founder | Resolved (founder directive, 2026-11-24) |
| OD-017 | Packaging of Operating Profiles as K11 packages | Admitting profiles by institution policy; profiles outside this repository | Founder, with Core Runtime | Open |

## OD-001: First implementation slice, with requirement IDs and acceptance criteria

- **Blocks:** every change under `core/`, `os/`, `shell/`, `applications/`, `contracts/`, and `tests/`.
- **Gap:** `AGENTS.md` (required workflow, step 3) requires a requirement ID, source reference, owner, implementation status, and acceptance criteria before any code change. The admitted engineering material is limited to service boundaries, invariants S1-S8, and shared contracts. Requirement governance and team packages are excluded (`harmonycare-engineering/governance/CONTENT_PROVENANCE.md`), and no team package is admitted (`harmonycare-engineering/teams/README.md`).
- **Needed:** the founder selects a first slice and admits its requirement IDs, source references, owner, status, and acceptance criteria into `harmonycare-engineering` under `harmonycare-engineering/governance/ADMISSION_POLICY.md`.
- **Candidate, not a decision:** a slice whose governing rules are already admitted and that needs no transport, endpoint, or cross-institution mechanics. One example is the single-institution Journal write path (K5 to K1) at the domain level, governed by S1, `harmonycare-engineering/integration/event-schemas/EVENT_RULES.md`, and the idempotency rules in `harmonycare-engineering/integration/api-contracts/CONTRACT_MODEL.md`. Even this slice needs an approved event-envelope decision first, because field-level schemas are deliberately absent (`EVENT_RULES.md`).
- **Proposed resolution (2026-11-23):** the founder directed a first slice, the Journal write path from a local API through K4, K3 and K5 to K1 and a K2 projection, with eight acceptance criteria. [PDR-0003](0003-first-core-vertical-slice.md) records it, with every interface marked provisional pending OD-013 and OD-015. Admitting the slice's requirement IDs into `harmonycare-engineering` under `ADMISSION_POLICY.md` is still outstanding.

## OD-002: Shared K1-K12 service inventory

- **Blocks:** Core component boundaries (OD-004) and the ownership map (OD-010).
- **Gap:** `harmonycare-engineering/architecture/core-contracts/CORE_SERVICES.md` defines the normative boundaries as K1-K12 "as inventoried in" `../system-overview/ARCHITECTURE_INVENTORY.md`. That inventory is not admitted (`CONTENT_PROVENANCE.md` excludes the architecture inventory), so the reference does not resolve. Admitted documents state responsibilities for K1, K3, K5, K7, K8, K11, and K12 (`CORE_SERVICES.md`) and mention a K9 attestation profile (`harmonycare-engineering/integration/integration-tests/CONFORMANCE.md`). K2, K4, K6, and K10 are not described.
- **Needed:** either the admission of a shared inventory (identifier, responsibility, kernel or standard class, and owner for each service) or an amendment to `CORE_SERVICES.md` that removes the unresolved reference.
- **Until then:** do not infer K2, K4, K6, or K10 from names, numbering, or any other document.
- **Note (2026-11-23):** the founder's engineering handoff names K1-K12 and directs work on K2 (Institutional Model) and K4 (Identity and Registries). PDR-0003 uses those two names only within that directive. A shared inventory still needs to be admitted.

## OD-003: Implementation-facing metadata for shared contracts

- **Blocks:** artifacts in `contracts/` and any implementation of a shared contract.
- **Gap:** `AGENTS.md` ("Interface and schema discipline") requires every implementation-facing contract to identify its owner, version, compatibility policy, security obligations, offline behaviour, idempotency rules, and conformance tests. The admitted documents in `harmonycare-engineering/integration/api-contracts/`, `integration/event-schemas/`, and `integration/integration-tests/` state no owner or version. `contract-catalogue.csv` records owners for XWC-01 to XWC-14 and NCS. Team responsibilities in `dependency-matrix/TEAM_DEPENDENCIES.md` suggest likely owners for some other contracts, but the contract documents themselves record no owner, version, or compatibility policy.
- **Needed:** a metadata block for each contract, or a contract register in `harmonycare-engineering`, admitted and coordinated under `harmonycare-engineering/governance/COORDINATED_CHANGES.md`.

## OD-004: Core workspace, crate boundaries, storage layout, and service language

- **Blocks:** any crate under `core/`.
- **Gap:** `core/README.md` states that no crate is created until component boundaries, storage layout, and service-language decisions are approved. `AGENTS.md` states that Rust is intended but that the statement approves no crate, service split, storage layout, or framework.
- **Depends on:** OD-001, OD-002, and OD-005.
- **Recommendation (Proposed):** once the first slice is accepted, create a Cargo workspace that contains only the crates that slice needs. Keep domain logic in a crate with no I/O, transport, or persistence dependencies (`AGENTS.md`, "Core implementation rules"). Defer service splits and storage engines until a slice requires them.
- **Proposed resolution (2026-11-23):** [PDR-0003](0003-first-core-vertical-slice.md) sections 4 and 6: a root Cargo workspace with `harmonycare-domain` (no I/O) and `harmonycare-runtime` (PostgreSQL, HTTP, binary), and three provisional migrations.

## OD-005: Rust toolchain, dependency, and offline-build policy

- **Blocks:** any crate.
- **Gap:** `AGENTS.md` requires pinned inputs, and builds that are reproducible or record why they differ. `harmonycare-engineering/integration/api-contracts/SUPPLY_CHAIN.md` requires admitted artefacts to have pinned-input provenance, a signature, an SPDX or CycloneDX SBOM, a vulnerability report, a release statement, a witnessed receipt, and institution-policy admission, with offline verification. None of the following is decided: the toolchain version and update cadence, the lockfile policy, dependency admission criteria (licence, maintenance, and advisories), the offline dependency source, or the SBOM format and generator. `SUPPLY_CHAIN.md` names no owner (OD-003).
- **Recommendation (Proposed):** pin an exact stable toolchain in `rust-toolchain.toml` with `rustfmt` and `clippy`. Commit `Cargo.lock`. Build with `--locked` from vendored or mirrored sources, so that builds work offline. Adopt dependency-policy and SBOM tools only as pinned, reviewed inputs; choosing those tools is part of this decision.
- **Partly applied (2026-11-23):** `rust-toolchain.toml` pins Rust 1.100.0 with `rustfmt` and `clippy`; `Cargo.lock` exists; the development script builds with `--locked`. PDR-0003 section 5 lists each dependency and why it was chosen. Vendoring, dependency admission criteria and SBOM tooling are still undecided.

## OD-006: harmonyCare OS base inputs and qualification criteria

- **Blocks:** any image definition under `os/`.
- **Gap:** `os/README.md` and `AGENTS.md` ("harmonyCare OS rules") state that no image is created or published until base digests, the licensing review, qualification criteria, and supply-chain controls are approved. The Cluster distribution selection, DG-OS-02, is open (`harmonycare-engineering/integration/api-contracts/OPEN_DESIGN_ITEMS.md`). Signing, SBOM, and provenance mechanics overlap OD-005.
- **Needed:** approved base image references and digests, a licensing review, qualification criteria, and the DG-OS-02 decision.

## OD-007: harmonyCare Shell contracts

- **Blocks:** any UI under `shell/`.
- **Gap:** `shell/README.md` states that no UI is created until approved workspace, identity, peripheral, accessibility, offline, and session contracts are available. `harmonycare-engineering/integration/dependency-matrix/TEAM_DEPENDENCIES.md` names OS Engineering as the producer of the station hardened web runtime and peripheral broker. None of these contracts is admitted.
- **Needed:** an admitted contract for each of the areas listed above.

## OD-008: Shared-contract mechanics tracked in harmonycare-engineering

- **Blocks:** cross-institution messaging (XWC and K8), K3 policy enforcement, FHIR boundary mapping, and any error handling that depends on them.
- **Gap:** `harmonycare-engineering/integration/api-contracts/OPEN_DESIGN_ITEMS.md` and the "Required detailed design" section of `CONTRACT_MODEL.md` leave open the message envelope and signature profile; FHIR profiles and terminology bindings; the DG-POL-01 policy engine; retry backoff, the error vocabulary, and the cryptographic envelope; and the OP- items listed there. Field-level event schemas are absent by design (`EVENT_RULES.md`).
- **Rule:** these items are owned and resolved in `harmonycare-engineering` and are not duplicated here. Platform code must not anticipate their outcome.

## OD-009: Continuous-integration environment and review gates

- **Blocks:** enforcement that contributors cannot bypass locally, and adding contributors safely.
- **Gap:** `infrastructure/README.md` excludes hosted-service dependencies and remote publication steps from local infrastructure, and `AGENTS.md` prohibits automatic publication. It is undecided whether verification may run on a hosted CI service, and which checks must pass before a merge. The local hooks (PDR-0002) can be bypassed.
- **Options:** (a) local checks only; (b) hosted CI with read-only permissions, actions pinned by commit, no secrets, and no publication or artifact upload; (c) a self-hosted runner on hardware the founder or an institution controls.
- **Recommendation (Proposed):** (a) until the first crate exists, then (b) or (c). Configure required checks and branch protection before any second contributor gets write access.

## OD-010: Component ownership map

- **Blocks:** owner identification (`AGENTS.md`, required workflow, step 3) and code-owner review rules.
- **Gap:** `TEAM_DEPENDENCIES.md` names eight producing teams, but this repository's directories do not map one-to-one onto them. For example, `core/` is expected to hold services produced by several teams: K1 and K5 semantics by Core Runtime, K3 policy by Security & Identity, and K7 and K8 connectors by Federation & Connectivity.
- **Depends on:** OD-002.
- **Recommendation (Proposed):** assign an owner to each component when that component is accepted, and add a code-owners file only once the owning teams exist on the repository host.

## OD-011: Synthetic test-data labelling convention

- **Blocks:** the first test fixture.
- **Gap:** `tests/README.md` requires synthetic data to be clearly labelled, and `harmonycare-engineering/integration/integration-tests/CONFORMANCE.md` requires synthetic fixtures and labelled simulated systems. No convention defines where fixtures live, how the label is expressed, or how simulated counterparties are identified.
- **Recommendation (Proposed):** keep fixtures in dedicated fixture directories, each carrying a machine-readable synthetic-data label that `tools/verify-boundary.ps1` can enforce. Use reserved example domains (RFC 2606) and identifiers that are recognizably synthetic.

## OD-012: Record of compatible pairs for coordinated changes

- **Blocks:** the first coordinated contract change.
- **Gap:** step 5 of `contracts/COORDINATED_CHANGES.md` requires a record of which documentation and platform commits form a compatible pair. Where that record lives, and what it contains, is not defined.
- **Recommendation (Proposed):** a pairing record in both repositories that names both commits, the contract IDs and versions, and the conformance results.

## OD-013: Journal event envelope, canonical encoding, signature, and per-subject encryption

- **Blocks:** any consumer of Journal events outside this repository; K9 checkpoint registration; any personal data in the Journal.
- **Gap:** TPS §21.1 defines an event as a tuple that includes a signature, and a hash chain over `enc(e_n)`, but fixes neither the encoding nor the signature profile. `EVENT_RULES.md` deliberately omits field-level schemas. TPS §10.6 and §32.6 require identifying payload fields to be encrypted under per-person keys, so that erasure destroys the key; no key-management design is admitted.
- **Current provisional state:** PDR-0003 uses JSON with a fixed field order and recursively sorted keys, marked `harmonycare.journal.event/0-provisional`, with no signature and no encryption. It is acceptable only for synthetic, non-personal data.
- **Needed:** an admitted envelope and encoding (RFC 8785 JSON canonicalization is one candidate), a signature profile with institution-held keys, a per-subject encryption scheme, and an upcaster from the provisional format.

## OD-014: System of record for audit records

- **Blocks:** audit conformance for K3 (Appendix E WP-04) and K9 integration.
- **Gap:** TPS Table 5.3 names the Journal and the Attestation Log as the system of record for audit. The slice writes audit records to a separate, append-only table that is not hash-chained, so that a refused command appends nothing to the Journal (PDR-0003, acceptance criterion A8). Audit format (IHE ATNA and BALP, TPS §7.5) is not applied.
- **Options:** (a) audit events in the Journal, with refusals recorded as non-institutional audit events; (b) a separate hash-chained audit log checkpointed into K9; (c) the current table plus periodic K9 checkpoints.

## OD-015: Core command and query API binding

- **Blocks:** any client of the Core API other than the slice's own tests.
- **Gap:** `CONTRACT_MODEL.md` requires owned decisions for transport bindings, endpoint paths, field-level profiles and the error code vocabulary. The slice's `/v0/` paths, command envelope and error codes are provisional (PDR-0003 section 7). TPS §5.6 names FHIR R4 with SMART App Launch and "the Core's command and query APIs" for partners, without fixing them.
- **Rule until resolved:** no client outside this repository may depend on the `v0` API.

## OD-016: Supported developer environments and build hosts

- **Blocks:** onboarding further contributors; native Windows builds.
- **Gap:** on the founder's Windows 11 workstation, Smart App Control is in enforcement mode and blocks the unsigned build-script executables that cargo compiles (OS error 4551). The same toolchain works in the WSL Ubuntu distribution. Production targets Linux (harmonyCare OS on an Enterprise Linux 10 base; customer-managed Linux).
- **Recommendation (Proposed):** WSL Ubuntu, or any Linux host, as the supported build and test environment, through `infrastructure/dev/harmonyCare-dev.ps1` on Windows. Native Windows builds would need Smart App Control turned off, which is a workstation security decision for the founder. Revisit when build hosts are defined (OD-009).
- **Resolution (2026-11-24):** the founder directed that WSL Ubuntu remains the supported development environment and that Windows Smart App Control stays enabled. Linux build hosts for continuous integration remain part of OD-009.

## OD-017: Packaging of Operating Profiles as K11 packages

- **Blocks:** admitting or refusing a profile by institution policy; profiles maintained outside this repository.
- **Gap:** TPS §5.6 and §13.1 describe an Operating Profile as a signed K11 package with a capability manifest, admitted by the institution's K3 policy. Since PDR-0004 the hospital ops-registry is a separate crate behind the `Profile` seam, but it is compiled into the `harmonycare-node` binary, and nothing checks a manifest, signature or admission decision.
- **Needed:** the K11 package format and manifest, the signing and admission mechanics (shared with S8 and OD-005), and the runtime boundary between Core and profiles.

## OD-018: harmonyCare identifier migration

- **Blocks:** renaming the environment header, runtime settings, packages and persisted database identifiers.
- **Needed:** coordinated compatibility and migration decisions from the platform and engineering contract owners.