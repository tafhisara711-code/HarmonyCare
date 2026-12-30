# harmonyCare Platform — Instructions for AI Engineering Agents

Classification: SHARED_ENGINEERING

## Purpose

This file tells an AI coding agent how to understand and work in `harmonycare-platform` before the real build begins.

harmonyCare is intended to become an operating system for healthcare institutions. This repository is currently an approved engineering scaffold, not a working product. Do not infer implementation progress from directory names, documentation depth, or planned architecture.

## Authority and source order

Use sources in this order:

1. An explicitly approved task or issue.
2. Approved contracts and engineering documentation in the private `harmonyCare/harmonycare-engineering` repository.
3. This repository's `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, and component documentation.
4. Existing tests and code, once they exist.

The canonical TPS and Evidence Registers are founder-controlled and are not stored in either engineering repository. Never request that they be copied here. If approved documentation is insufficient, record an open engineering decision in `docs/decisions/open-decisions.md` and stop at the missing boundary. Do not invent a requirement, API, schema field, evidence result, regulatory status, or architectural exception.

Engineering records and code comments may cite the canonical TPS by section, table, figure or identifier, so that work stays traceable to its authority. They never copy or closely paraphrase TPS content. See `docs/decisions/README.md`, rule 2.

## Status language

Preserve these distinctions exactly:

- **Specified** — defined by an approved authoritative source.
- **Planned** — intended but not built.
- **Hypothetical** — a falsifiable claim awaiting evidence.
- **Modelled target** — a projection, not a measured result or commitment.
- **Validated** — supported by an approved evidence record.

Unless an approved evidence record says otherwise, do not describe a capability as implemented, production-ready, validated, compliant, certified, approved, safe, or effective.

## Repository map

| Path | Intended responsibility | Current state |
| :--- | :--- | :--- |
| `core/` | Rust implementation of approved harmonyCare Core components | Development-only Core (PDR-0003, PDR-0004; Proposed): synthetic data, loopback only; no profile concepts; see `core/README.md` |
| `profiles/` | Operating Profile code built on the Core seam (TPS §13.1) | Development-only hospital ops-registry (NovaOps) |
| `node/` | Process assembly: Core plus compiled-in profiles; end-to-end tests | Development-only `harmonycare-node` binary |
| `os/` | Future harmonyCare OS bootc image definitions and host integration | Documentation scaffold only |
| `shell/` | Future hardened shared-workstation shell | Documentation scaffold only |
| `applications/` | Future approved healthcare-profile applications | Documentation scaffold; `dev-console/` reserved for a development-only read-only console (`FRONTEND_HANDOFF.md`) |
| `contracts/` | Implementation-facing artifacts derived from approved contracts | Coordination guidance only |
| `tests/` | Future unit, property, integration, conformance, resilience, security, and safety tests | Documentation scaffold only |
| `infrastructure/` | Local development and test infrastructure | One development script, `dev/harmonyCare-dev.ps1` |
| `docs/decisions/` | Platform decision records and the register of open decisions | Process and register only; not a contract source |
| `tools/` | Local repository checks and opt-in Git hooks | Boundary and text-encoding checks only; no product code |

Directory presence is not permission to implement its full envisioned scope.

## Relationship to the engineering repository

`harmonycare-engineering` owns approved normative engineering documentation. This repository implements approved contracts; it does not silently define them.

A change affecting any of the following requires coordinated review in both repositories:

- API, command, query, or event semantics;
- message schemas and terminology bindings;
- ontology versions, compatibility ranges, migrations, or upcasters;
- authentication, authorization, policy, privacy, or audit obligations;
- cross-institution lifecycle, signing, idempotency, retry, offline, or attestation behavior;
- package manifests, supply-chain attestations, or conformance fixtures;
- OS or runtime assumptions exposed to Core, applications, or integrations.

Follow `contracts/COORDINATED_CHANGES.md`. Code is not a substitute for an approved contract.

## Non-negotiable engineering boundaries

- An institution owns and writes its own institutional state. Do not introduce remote writes into another institution's Journal.
- Local-critical behavior must not depend on an external harmonyCare-operated service.
- Cross-institution cooperation uses approved messages and agreements, not shared mutable institutional state.
- Access and outbound flows must pass approved local policy enforcement.
- Human authority, safety gates, privacy, auditability, reversibility, and institutional sovereignty must not be weakened for convenience.
- Do not centralize patient or institutional data as an implementation shortcut.
- Do not add hidden telemetry, cloud uploads, external AI calls, or automatic publication.
- Never use real patient, production, or institutional data in development fixtures.

Consult the approved shared boundaries and sovereignty invariants in `harmonycare-engineering` before implementing a component that touches these rules.

## Core implementation rules

- Rust is the intended primary language for harmonyCare Core, but no crate, service split, storage layout, or framework is approved merely by this statement.
- Start only from an approved component boundary and acceptance criteria.
- Keep domain logic separate from transport, persistence, and operating-system integration.
- Make ownership, idempotency, time, provenance, authorization, and error semantics explicit.
- Prefer small, testable components over speculative frameworks.
- Do not create placeholder services whose names imply completed capabilities.

## harmonyCare OS rules

- The approved direction is an image-based Linux system using bootc and bootable OCI images.
- The Enterprise Linux 10 family is the defined base family; AlmaLinux OS 10 is the production-default direction in the approved architecture.
- Institution configuration must remain separate from signed image layers.
- Builds must be reproducible or record why they differ.
- Images and packages require pinned inputs, signatures, SBOMs, provenance, admission checks, health checks, rollback, and offline installation support as specified by approved work.
- Do not create or publish an image until base digests, licensing review, qualification criteria, and supply-chain controls are approved.

## Interface and schema discipline

- Do not fabricate endpoints, routes, error codes, event fields, FHIR profiles, terminology bindings, retry policies, or signature envelopes.
- Conceptual interfaces must remain conceptual until a detailed-design decision is approved.
- Every implementation-facing contract must identify its owner, version, compatibility policy, security obligations, offline behavior, idempotency rules, and conformance tests.
- Changes must be backward-compatible unless an approved migration says otherwise.

## Security and confidentiality

Never add any of the following to this repository, its history, issues, logs, test artifacts, or build output:

- the canonical TPS or either Evidence Register;
- founder-vault files, approval records, strategy, finances, or confidential research plans;
- team-restricted packages not approved for every repository reader;
- credentials, private keys, tokens, production configuration, or institutional secrets;
- patient, workforce, genomic, or other real personal data.

`.gitignore` is defense in depth, not a confidentiality boundary. If sensitive content enters Git history, stop immediately. Do not push, rewrite, or conceal the event without founder-directed incident handling.

## Required workflow before changing code

1. Read this file and the root `README.md`, `CONTRIBUTING.md`, and `SECURITY.md`.
2. Inspect the relevant component directory and approved engineering contract.
3. Identify the requirement ID, source reference, owner, implementation status, and acceptance criteria.
4. List unresolved mechanics. Do not fill gaps through assumption.
5. Determine whether the change requires a paired documentation or contract update.
6. State the smallest safe implementation slice.
7. Add or update tests before claiming completion.
8. Run relevant formatting, static analysis, unit, property, integration, conformance, and security checks.
9. Run `tools/verify-boundary.ps1`, then review the complete diff for confidentiality, status overstatement, and unapproved interface creation. The script supplements this review; it does not replace it.
10. Report completed work, tests actually run, failures, open decisions, and evidence still required.

## Definition of done

A change is complete only when:

- it implements an approved requirement without broadening scope;
- source and contract references remain traceable;
- relevant tests pass and their results are reported honestly;
- security, privacy, sovereignty, safety, offline, and compatibility obligations are preserved;
- documentation and implementation agree;
- no confidential or real-world sensitive data are present;
- no planned or modelled capability is represented as validated;
- any coordinated repository change has been reviewed as a compatible pair.

Passing engineering tests does not independently change Evidence Register status.

## When to stop

Stop and request an approved decision when:

- authoritative sources conflict;
- required mechanics are unspecified;
- a change would cross a repository or confidentiality boundary;
- a safety, privacy, security, sovereignty, or regulatory obligation is unclear;
- real data or credentials appear;
- completion would require claiming evidence or approval that does not exist.

Do not solve ambiguity by silently redesigning harmonyCare.
