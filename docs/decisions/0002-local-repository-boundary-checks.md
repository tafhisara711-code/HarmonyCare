# PDR-0002: Local repository boundary checks

Classification: SHARED_ENGINEERING

| Field | Value |
| :--- | :--- |
| Status | Proposed |
| Date | 2026-11-23 |
| Decision owner | Founder |
| Approval | None yet |
| Scope | Local, read-only repository tooling: `tools/verify-boundary.ps1`, its tests, and opt-in Git hooks. No product behaviour, network access, or publication. |
| Sources | `AGENTS.md` (Security and confidentiality; Required workflow, step 9); `SECURITY.md`; `CONTRIBUTING.md`; `harmonycare-engineering/tools/verify-boundary.ps1` |

## Context

`AGENTS.md`, `SECURITY.md`, and `CONTRIBUTING.md` prohibit canonical sources, Evidence Registers, founder-vault material, restricted packages, credentials, and real personal data in this repository and in its history. They also state that `.gitignore` is not a confidentiality boundary. Until now, only manual review enforced these rules. `harmonycare-engineering/tools/verify-boundary.ps1` checks file names and vault path segments in the working tree only.

## Decision (proposed)

1. `tools/verify-boundary.ps1` checks paths and text against the rules listed in `tools/README.md`. The rules cover canonical and vault names and paths; key and environment files; classification markers; private keys and known credential-token formats; and text encoding, control characters, and line endings. Wording that may overstate a capability's status is reported as an advisory only, because only a reviewer can judge it.
2. By default the check scans every working-tree file, including ignored files, and the Git index. The `-History` switch adds every path in reachable history and every stored object, including unreachable objects.
3. Reports give the rule, the location, and the line numbers, never the matched content, so a report can be shared without spreading what it found.
4. The check is read-only, contacts no network service, and reads nothing outside the repository. It exits with 0 for a pass, 1 for a violation, and 2 when it cannot run, so a check that cannot run fails closed.
5. Opt-in hooks in `tools/git-hooks/` run the check before every commit and, with `-History`, before every push.
6. The check is written in PowerShell, for parity with `harmonycare-engineering/tools/verify-boundary.ps1`, and runs on Windows PowerShell 5.1 and PowerShell 7 or later. `tools/test-verify-boundary.ps1` exercises every rule and both hooks against synthetic repositories.

## Limits

- The check is pattern-based. It does not detect paraphrased confidential text, real personal data, or credential formats it does not know. It supplements the review that `AGENTS.md` requires and does not replace it.
- Cloning does not install the hooks, and `--no-verify` bypasses them. Enforcement that a contributor cannot bypass locally needs a review gate on the repository host (OD-009).
- PowerShell is not part of a default Enterprise Linux installation. The language for repository tooling should be revisited when Linux build hosts are defined (OD-005, OD-009).

## Consequences

- Where the hooks are enabled, a finding stops the commit or the push. A finding that is already in history is handled under `SECURITY.md`: stop, do not push or rewrite history, and report it privately to the founder.
- Rule changes are reviewed like code, and every rule keeps at least one synthetic test.
