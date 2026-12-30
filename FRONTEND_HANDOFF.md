# Frontend Handoff: harmonyCare Core Milestone 1

Classification: SHARED_ENGINEERING

For the frontend engineer, Codex, building a **read-only development console** on the local harmonyCare API. Its job is to display the operational resource registry and the Journal status without changing any backend code. Everything here is development-only: synthetic data, localhost, no real identity. Read `AGENTS.md` first; it binds you too. The full API reference is [`docs/api/local-api-v0.md`](docs/api/local-api-v0.md).

## 1. Start the API

Prerequisites: Windows with WSL `Ubuntu`, and the Podman container `harmonycare-postgres` running (`podman start harmonycare-postgres`). From the repository root, in Windows PowerShell:

```text
powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 serve
```

The node migrates, verifies the Journal hash chain, and logs `listening address=127.0.0.1:8080`. Stop it with Ctrl+C, or with `wsl -d Ubuntu -- pkill -TERM -x harmonycare-node`. Check it with:

```text
curl -s http://127.0.0.1:8080/healthz
```

The database password is read from the container at run time. You never need it, and it must never appear in the frontend, its configuration or its repository files.

## 2. Base URL and dev proxy

- **API base URL:** `http://127.0.0.1:8080`. It is reachable from Windows through WSL localhost forwarding, and binds to loopback only.
- **No CORS.** The API sends no `Access-Control-*` headers, and preflight requests get `405`. Serve the UI from a dev server bound to `127.0.0.1` and proxy `/v0` and `/healthz` to the API, so that every browser request is same-origin. For example, with Vite:

```js
// vite.config.js (example)
export default {
  server: {
    host: '127.0.0.1',
    proxy: { '/v0': 'http://127.0.0.1:8080', '/healthz': 'http://127.0.0.1:8080' },
  },
};
```

Do not ask for CORS on the backend; that is a backend change and out of scope.

## 3. Endpoints the console uses (read-only)

| Method and path | Who may call it | Shows |
| :--- | :--- | :--- |
| `GET /healthz` | anyone | API and database status |
| `GET /v0/journal/head` | `synthetic-ops-coordinator`, `synthetic-ward-viewer` | Journal status |
| `GET /v0/profiles/hospital/ops/resources` | `synthetic-ops-coordinator`, `synthetic-ward-viewer` | Resource registry |

Exact responses, captured from the running node (compact JSON as sent):

```text
GET /healthz
200 {"database":"reachable","environment":"development","institution_id":"synthetic-hospital.example.org","status":"ok"}

GET /v0/journal/head          Authorization: Bearer dev-actor:synthetic-ward-viewer
200 {"hash":"09b9caf5c56dbfdd9320f2b0f186c4cef55d34a9f721147d1b66dfe6fa08a9da","institution_id":"synthetic-hospital.example.org","sequence":5}

GET /v0/profiles/hospital/ops/resources          Authorization: Bearer dev-actor:synthetic-ward-viewer
200 {"as_of_sequence":5,"resources":[
  {"display_name":"Synthetic OR-01","journal_sequence":1,"kind":"operating_room",
   "local_id":{"namespace":"synthetic.example.org","value":"OR-01"},
   "registered_at":"2026-11-23T22:49:52.372407Z","registered_by":"synthetic-ops-coordinator",
   "resource_id":"b5b1e94a-6542-4742-9ba0-5fb7746c12e4","retraction":null,"status":"active",
   "valid_from":"2026-11-23T22:49:52.372398Z"},
  {"display_name":"Synthetic Infusion Pump 1","journal_sequence":4,"kind":"equipment",
   "local_id":{"namespace":"synthetic.example.org","value":"EQ-01"},
   "registered_at":"2026-11-24T09:11:58.039889Z","registered_by":"synthetic-ops-coordinator",
   "resource_id":"58a960b3-de93-449e-a2da-e471c738e14d",
   "retraction":{"journal_sequence":5,"reason":"entered_in_error","retracted_at":"2026-11-24T09:12:12.209180Z","retracted_by":"synthetic-ops-coordinator"},
   "status":"retracted","valid_from":"2026-11-24T09:11:58.039889Z"}]}
```

The resources response was shortened to two of its five entries. Field definitions are in the API reference. The essentials:

- `kind` is `operating_room`, `bed_space` or `equipment`.
- `status` is `active` or `retracted`, and retracted entries stay in the list.
- `retraction` is `null` or an object.
- Times are UTC with microseconds.
- The list is ordered by `journal_sequence`.

## 4. Development-only identity

Send `Authorization: Bearer dev-actor:<actor-id>` on every `/v0` request.

| Actor id | Use it to show |
| :--- | :--- |
| `synthetic-ops-coordinator` | Everything (also the only actor that may write, which the console does not do) |
| `synthetic-ward-viewer` | The normal read-only view |
| `synthetic-unassigned` | The 403 state |

This credential is **not a secret and not authentication**. It names a synthetic actor and the API trusts it, only because it runs on localhost with synthetic data. Offer it as an "acting as" selector visibly labelled *development identity*. Never present it as a login, never add password fields, and never build anything resembling a real sign-in.

## 5. Errors to handle

Errors have the body `{"error": {"code": "...", "message": "..."}}`. Branch on `code`; show `message` to developers only.

| Status | `code` | Console behaviour |
| :--- | :--- | :--- |
| 401 | `auth.missing_credential`, `auth.malformed_credential`, `auth.unknown_actor` | Ask to pick a development actor |
| 403 | `policy.missing_role` | "This actor may not view this" |
| 404, 405 | (no body) | Treat as a client bug |
| 500 | `internal.store_error` | Show an error and allow a retry |
| 503 | (`/healthz`: `"database": "unreachable"`) | Database down: show stale data as stale |
| network error | | Node not running: show "API offline" and how to start it |

Captured: `GET /v0/profiles/hospital/ops/resources` as `synthetic-unassigned` returns `403 {"error":{"code":"policy.missing_role","message":"denied by dev-role-policy/0.2.0: the actor holds none of the roles this action requires"}}`.

## 6. Read-only integration guidance

- **Use only the three GET endpoints.** Do not call `POST /v0/commands` from the console in this milestone. Create test data with the `curl` examples in the API reference.
- **Journal status panel:** show the institution, the sequence, and a shortened hash (the first 12 characters), plus health from `/healthz`. The chain was verified when the node started; a running node implies a verified chain.
- **Freshness:** poll `/v0/journal/head` every few seconds, and refetch resources only when `sequence` changes. `as_of_sequence` equals the head sequence; show it next to the list.
- **Registry view:** show kind, local id, display name and status. Show retracted entries distinctly, with their reason and time; do not hide them.
- **Honesty labels (TPS Appendix E.1):** show a permanent banner saying *Development: synthetic data only: not for clinical use*. The API sends the same text in the `x-harmonycare-environment` header.
- **Robustness:** ignore unknown JSON fields, because v0 may add some. Never assume a particular key order.
- **Privacy and supply chain:** no telemetry, analytics, external fonts or CDNs, and no calls to any host other than the local proxy. No real data of any kind.

## 7. Where the code goes, and Git workflow

- Put the console in **`applications/dev-console/`**. Do not use `shell/`: harmonyCare Shell is blocked by OD-007.
- **Do not modify:** `core/`, `profiles/`, `node/`, any `migrations/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `infrastructure/`, `tools/` or `docs/decisions/`. If the console needs a backend change, stop and raise it with the founder.
- **Branch and worktree.** Work in your own worktree on your own branch, based on the milestone branch:

  Run it from the repository root:

  ```text
  git worktree add ../harmonycare-platform-frontend -b feature/frontend-dev-console feature/core-milestone-1
  ```

  If Git reports "dubious ownership", stop and ask the founder. Do not add a global `safe.directory`.
- **Before every local commit:** run `tools/verify-boundary.ps1`, keep text files UTF-8 with LF line endings, and keep PowerShell files ASCII-only. `node_modules/` and build output are ignored, but never commit generated bundles.
- **No push, no pull request, no remote changes** without the founder's explicit approval. Never push to `main`.

## 8. Known limitations and missing features

Not available in Milestone 1:

- **Real identity and access control.** Identity is development-only, there is no authentication, and policy is a static role table.
- **List features:** no pagination, filtering or search (the registry returns everything).
- **Other reads:** no Journal event list, no audit-trail endpoint, no push updates (poll instead).
- **API description and transport:** no OpenAPI document, CORS or TLS.
- **Further capabilities:** no A2 approvals (WP-06), no resource states beyond `active` and `retracted`, and no other profiles.
- **API stability:** every path, field and code is provisional (`v0`) and may change before an admitted contract exists (OD-015).
