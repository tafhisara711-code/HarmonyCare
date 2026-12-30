# PDR-0001: Byte-exact repository storage and text encoding

Classification: SHARED_ENGINEERING

| Field | Value |
| :--- | :--- |
| Status | Proposed |
| Date | 2026-11-23 |
| Decision owner | Founder |
| Approval | None yet |
| Scope | How this repository stores text files. No product behaviour. |
| Sources | `AGENTS.md` (harmonyCare OS rules: reproducible builds); `harmonycare-engineering/README.md` (admission by exact hash) |

## Context

Files enter the harmonyCare engineering repositories only after the founder approves their exact content hash. That approval is only meaningful if the bytes a reviewer hashes are the bytes that Git stores and that every later checkout reproduces.

Git's end-of-line conversion breaks that chain. With `core.autocrlf=true`, the Git for Windows default, Git stores LF but writes CRLF into the working tree whenever it checks a file out. Re-cloning on such a machine gives every approved file a different hash on disk, even though the stored content is unchanged. Whether this happens depends on each contributor's configuration, not on the repository. A test with `core.autocrlf=true` confirmed the behaviour for both new and existing files.

Every file admitted so far uses LF and matches its approved hash. Nothing yet stops a later checkout or commit from breaking that.

Encoding errors have also passed review unnoticed. In November 2026, twelve admitted `harmonycare-engineering` documents were found to contain UTF-8 text that had been decoded with a legacy code page and encoded again. Windows PowerShell 5.1 reads a script that has no byte-order mark using the legacy code page, so non-ASCII literals in PowerShell scripts are a known cause of this defect.

## Decision (proposed)

1. `.gitattributes` unsets the `text` attribute for every path, so Git stores and checks out exact bytes on every platform, whatever `core.autocrlf` is set to. Common binary formats are marked `binary`.
2. Text files are UTF-8 without a byte-order mark.
3. PowerShell files are ASCII-only, so every supported PowerShell version reads them the same way.
4. Text files use LF line endings. The only exception is Windows batch files (`.bat`, `.cmd`), which use CRLF throughout.
5. `.editorconfig` states these defaults for editors, and `tools/verify-boundary.ps1` enforces items 2 to 4 (PDR-0002).

## Consequences

- An approved hash, the committed blob, and every checkout of a file agree byte for byte, on every platform.
- Git no longer converts line endings, so a file saved with CRLF is stored with CRLF. The boundary check rejects it before commit, and editors that honour `.editorconfig` write LF in the first place. Editors without EditorConfig support need LF set explicitly; in Visual Studio Code, that is the `files.eol` setting.
- No existing file changes. Every admitted file already uses LF and contains no byte-order mark.

## Alternatives considered

- **`* text=auto eol=lf`.** Git would normalize line endings, but a file saved with CRLF would then differ on disk from what Git stores until it is checked out again. Its working-tree hash would not match the committed content.
- **No attributes.** Behaviour depends on each contributor's `core.autocrlf`, so approved hashes stop being reproducible across machines.
