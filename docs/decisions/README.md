# Platform Decision Records

Classification: SHARED_ENGINEERING

This directory records decisions about this repository's own mechanics, tooling, and implementation structure. It also holds the register of open decisions that block implementation.

It is not a source of normative contract or architecture truth. API, command, event, schema, ontology, policy, and cross-institution semantics are decided and owned in `harmonycare-engineering`, and so are the detailed-design decisions that `harmonycare-engineering/integration/api-contracts/CONTRACT_MODEL.md` requires. A record here may cite such a decision. It never substitutes for one. See `contracts/COORDINATED_CHANGES.md`.

## Records

| ID | Title | Status |
| :--- | :--- | :--- |
| [PDR-0001](0001-byte-exact-repository-storage.md) | Byte-exact repository storage and text encoding | Proposed |
| [PDR-0002](0002-local-repository-boundary-checks.md) | Local repository boundary checks | Proposed |
| [PDR-0003](0003-first-core-vertical-slice.md) | First harmonyCare Core vertical slice (development only) | Proposed; amended by PDR-0004 |
| [PDR-0004](0004-milestone-1-review-corrections.md) | Milestone 1 review corrections | Proposed |

Decisions that block work are listed in [open-decisions.md](open-decisions.md).

## Status values

| Status | Meaning |
| :--- | :--- |
| Open | The decision is needed. Required inputs are missing, or no option is recommended yet. |
| Proposed | An option is recommended and awaits the decision owner. Work that depends on it does not start. |
| Accepted | The decision owner accepted it. The record names the approver's role and the date. |
| Rejected | Considered and declined. The record is kept for history. |
| Superseded | Replaced by the record it names. |

These values describe decisions, not capabilities. Accepting a decision never changes a capability's status (Specified, Planned, Hypothetical, Modelled target, or Validated; see `AGENTS.md`), and it never means that anything has been built or validated.

## Rules

1. Record a decision when a choice constrains later work and no approved source already fixes it.
2. Cite sources so that every decision is traceable to its authority, without copying confidential content:
   - Cite approved engineering sources by repository path and by requirement, invariant or contract ID.
   - Cite the canonical TPS only by identifier: section, table, figure, or a named ID such as `TPS §21.1`, `Table 5.1`, `NN3`, `S1` or `H-REL-01`. A citation says where a requirement lives; it does not reproduce it.
   - Do not quote, copy or closely paraphrase TPS passages, tables, worked examples or business content. Summarise the engineering consequence in your own words.
   - Mathematical notation may be restated only where an implementation must match it exactly, such as the Journal hash-chain formula, and always with its citation.
   - Never cite or reproduce Evidence Register entries, statuses or outcomes, or any other founder-vault material, and never link to a path outside the two engineering repositories.
3. State what is unknown. A gap that approved sources do not close is recorded as Open; it is not resolved by assumption.
4. Only an Accepted record authorizes work, and only within its stated scope.
5. Do not change the decision in an Accepted record. Write a new record that supersedes it.

## Template

Copy the template into `NNNN-short-title.md`, using the next free number.

```markdown
# PDR-NNNN: Title

Classification: SHARED_ENGINEERING

| Field | Value |
| :--- | :--- |
| Status | Open, Proposed, Accepted, Rejected, or Superseded by PDR-NNNN |
| Date | YYYY-MM-DD |
| Decision owner | Role with authority to accept the decision |
| Approval | Approver role and date, once Accepted |
| Scope | What the decision covers and what it excludes |
| Sources | Repository paths and requirement, invariant, or contract IDs |

## Context

The forces behind the decision, with their sources, and what is unknown.

## Decision

The chosen option, stated so that compliance can be checked.

## Consequences

What becomes easier, harder, or required, including any follow-up records.

## Alternatives considered

The options not chosen, and why.
```
