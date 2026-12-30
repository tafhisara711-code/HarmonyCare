# harmonyCare Development Console

Local, read-only frontend for Core Milestone 1. Overview, Resource registry, Journal monitor and System status show reads from the synthetic institution.

Open **Actor layouts** in the sidebar to tour three workspaces. The layout links change the screen. **Development identity** selects the actor for the actual reads and starts as Ward viewer on a fresh page load. Switching layouts preserves that selection.

| Screen | Focus |
| --- | --- |
| [Operations coordinator](app/layouts/coordinator/README.md) | Journal, registry and a planned approval queue with a sample expiry clock |
| [Ward viewer](app/layouts/ward/README.md) | Searchable registry, Journal and a planned capacity board |
| [Administrator](app/layouts/administrator/README.md) | Endpoint diagnostics, registry, Journal and planned audit and event lists |

## Run on Windows with the Rust node in WSL

Use Node.js 24 LTS or another version allowed by `package.json`. Use the existing WSL Ubuntu setup and synthetic `harmonycare-postgres` container described in the [frontend handoff](../../FRONTEND_HANDOFF.md).

Open PowerShell at the platform checkout root and start the node in terminal 1.

```powershell
podman start harmonycare-postgres
powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 serve
```

The node listens on `127.0.0.1:8080`. A separate PowerShell check, `curl.exe http://127.0.0.1:8080/healthz`, should return `"database":"reachable"`. The backend launcher supplies the database connection at run time.

In a second PowerShell terminal at the same checkout root, start the console.

```powershell
Set-Location applications/dev-console
npm.cmd ci
npm.cmd run dev
```

Open [localhost on port 3000](http://localhost:3000). The console binds to IPv4 loopback. If your browser resolves only IPv6 for localhost, use [127.0.0.1 on port 3000](http://127.0.0.1:3000).

### Run the console inside WSL

Start the container and node using the PowerShell commands above. In that same WSL Ubuntu distribution, change into `harmonycare-platform/applications/dev-console`.

```bash
curl --fail http://127.0.0.1:8080/healthz
npm ci
npm run dev
```

Open [localhost on port 3000](http://localhost:3000) in Windows with WSL localhost forwarding enabled. Run `npm ci` in the OS hosting Next.js so npm installs native packages for that OS.

### Tour and recovery check

1. Open Overview and check the institution, registry count, Journal sequence, and last successful data refresh.
2. Open Resource registry. Sort or filter the table, then select a resource name to view its full ID and lifecycle fields. Retracted resources remain visible.
3. Open Journal monitor to view the full hash and the startup-verification explanation.
4. Open System status and select **Unassigned actor** to exercise the real HTTP 403 responses. Return to **Ward viewer**.
5. Stop the Rust node in terminal 1. Select **Refresh data** or wait for the next visible-tab check. Overview shows **API offline** and marks retained values stale. Restart the node using the serve command and watch the console recover.

## API integration

The console owns a single same-origin Next.js Route Handler at `GET /api/console`. The Rust origin and development identity are set on the server. The handler checks local host and origin, allows the three documented synthetic actors, validates its optional head token, and uses three fixed upstream reads.

| Rust endpoint | Source for |
| --- | --- |
| `GET /healthz` | API and PostgreSQL health, environment and institution |
| `GET /v0/journal/head` | Sequence, hash and Journal institution |
| `GET /v0/profiles/hospital/ops/resources` | Registry sequence and documented resource fields |

The [v0 API reference](../../docs/api/local-api-v0.md) and the Rust routes govern the payloads. Registry reads use the profile-scoped path. Journal and registry requests use the server-selected synthetic identity. The normal actor has read permissions, and the unassigned actor supports the denial demonstration. Rust audits identified reads. The browser sends only same-origin requests to Next.js. The Next.js launcher disables telemetry and the interface uses system fonts.

Each upstream request has a 2.5-second timeout. Requests and responses use `no-store`. While visible, a tab checks health and the head about every eight seconds after the prior check, and checks again when it becomes visible. It skips the registry refetch while the last complete registry matches the current institution, sequence and hash. Manual refresh rechecks the registry. When readings disagree or a check fails, the console identifies stale data and retries. The tab keeps its last successful snapshot in memory and clears it on actor changes, authorization rejection for the affected data, or an observed institution change.

Last successful connection is the time of a successful health check. Last successful data refresh reflects a successful check with a matching Journal and registry. Both are console-tracked times in UTC. The total registered count is derived from the complete registry and includes retracted entries.

The Rust node performs chain verification on startup. The console displays the current head and labels its verification inference. The current API returns a full registry and supplies no server-side search, pagination, Journal history, or verification attestation. The browser sorts and filters the received records and renders 25 rows at a time. TanStack Table and virtualization were unnecessary for these controls.

## Verify the production build

In `applications/dev-console`, run `npm run typecheck`, `npm run lint`, then `npm run build`. Start the production output with `npm start`. Run the test suites and benchmark in another terminal.

```text
npm test
npm run test:live
npm run bench
npm run bench -- --layouts
```

On Windows use `npm.cmd` where PowerShell blocks the npm script shim. Browser tests use installed Edge on Windows. For Chromium in WSL, run `npx playwright install chromium`. The component suite intercepts the console endpoint only inside its test browser. Live tests compare the console responses to the running Rust API. The benchmark writes raw readings and screenshots to ignored `artifacts/`. See [validation results](VALIDATION.md).

## Repository layout

The console lives in the `harmonycare-platform` monorepo under `applications/dev-console/`. Run the commands above from a checkout containing the actor layouts. Before switching branches in a shared checkout, coordinate with anyone using it.
