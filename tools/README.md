# Tools

Classification: SHARED_ENGINEERING

Local repository checks. Nothing here contacts a network service, reads material outside the repository, configures a remote, or publishes. Rationale: [PDR-0002](../docs/decisions/0002-local-repository-boundary-checks.md).

## verify-boundary.ps1

A read-only check of every working-tree file, including files that Git ignores, and of the Git index:

```text
powershell -NoProfile -ExecutionPolicy Bypass -File tools/verify-boundary.ps1    # Windows PowerShell 5.1
pwsh -NoProfile -File tools/verify-boundary.ps1                                  # PowerShell 7 or later
```

Add `-History` to also check every path in reachable history and every object in the object database, including unreachable objects. Output names the rule, the location, and the line numbers. It never repeats the matched content.

| Exit code | Meaning |
| :--- | :--- |
| 0 | No violations. Advisory notes may still need review. |
| 1 | One or more violations. |
| 2 | The check could not run, for example because Git refused the repository. |

| Rule | Finds | Applies to |
| :--- | :--- | :--- |
| `NAME-CANONICAL` | File names matching `harmonycare_TPS*` or `*Evidence_Register*` | Paths and link targets |
| `PATH-VAULT` | A path segment named `founder-vault`, `founder-private`, or `review-staging` | Paths and link targets |
| `FILE-CREDENTIAL` | `.pem`, `.key`, `.p12`, `.pfx`, `.jks`, `.keystore`, `.ppk`, and `.kdbx` files; SSH private-key file names; `.netrc` and `.pgpass`; `.env` files other than `.env.example` | Paths |
| `CLASSIFICATION` | A restricted classification marker anywhere, or a classification declaration other than `SHARED_ENGINEERING` | Text |
| `SECRET-PRIVATE-KEY` | PEM and PGP private-key blocks | Text |
| `SECRET-TOKEN` | Known token formats: GitHub, AWS access key IDs, Slack, Google API keys, Anthropic and OpenAI keys, and JSON Web Tokens | Text |
| `TEXT-UTF8` | Text that is not valid UTF-8 | Text |
| `TEXT-BOM` | A UTF-8 byte-order mark | Text |
| `TEXT-MOJIBAKE` | UTF-8 that was decoded with a legacy code page and encoded again | Text |
| `TEXT-CONTROL` | Control characters other than tab, LF, and CR, and invisible format characters such as bidirectional overrides | Text |
| `TEXT-EOL` | A CR line ending, except in `.bat` and `.cmd` files, which must use CRLF throughout | Text |
| `TEXT-PS-ASCII` | A non-ASCII character in a PowerShell file | Text |
| `STATUS-LANGUAGE` | Advisory: wording that may state a capability's status (`AGENTS.md`, "Status language") | Working-tree text |
| `CONTENT-SKIPPED` | Advisory: content larger than 10 MB was not scanned | All scopes |

"Text" means content with no NUL byte in its first 8000 bytes, the heuristic Git uses. Binary files are checked by path only. In `-History` mode, commit and tag objects are checked as text too.

## Git hooks

Enable the hooks once per clone:

```text
git config core.hooksPath tools/git-hooks
```

`pre-commit` runs the check. `pre-push` runs it with `-History`. A violation, or a check that cannot run, stops the commit or push. Hooks are a convenience, not a control: cloning does not install them, and `--no-verify` bypasses them.

On Linux and macOS the hook files must be executable. Stage them with `git add --chmod=+x tools/git-hooks/pre-commit tools/git-hooks/pre-push`.

## Tests

```text
powershell -NoProfile -ExecutionPolicy Bypass -File tools/test-verify-boundary.ps1
```

The tests build temporary Git repositories outside this one, seed them with synthetic violations that are assembled at run time, and delete the repositories afterwards. The push test pushes only to a local bare repository. Every rule and both hooks have at least one case.

## When the check fails

Fix the file before you commit. If the finding is confidential material, a credential, or personal data that is already in a commit, stop. Do not push, rewrite, or delete history. Report it privately to the founder as `SECURITY.md` requires.

If Git reports "dubious ownership", the repository directory belongs to another account. Confirm that the directory is yours, then either take ownership of it or run `git config --global --add safe.directory <path>`.

## Limits

The check matches names and patterns. It does not find paraphrased confidential text, real personal data, or credential formats it does not know. It supplements the review in `AGENTS.md` (required workflow, step 9); it does not replace it.
