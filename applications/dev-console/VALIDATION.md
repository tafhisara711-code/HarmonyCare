# Mission 001 engineering report

## Actor layouts reviewed on 26 November 2026

Three static role pages on `feature/console-layouts` reuse the live read-only integration. Each has a [screen README](README.md) describing its fields and missing API support. The test node returned four synthetic PostgreSQL resources (three active, one retracted) and Journal sequence 5. The selected development identity is independent of the layout. Administrator has no backend identity.

Strict TypeScript, zero-warning ESLint and the Next.js production build passed. All 12 browser tests and four live integrations passed. Axe reported zero violations for each new layout at 768 × 1024 in light mode and 2560 × 1440 in dark mode. Tests covered keyboard interaction, filters, paused and expired countdowns, actor changes and reduced-motion mode. HTTP 403 was reproduced using the live unassigned actor. The live administrator screen showed API offline after the Rust process stopped and recovered automatically after restart. HTTP 401 and database degradation (503) were exercised with browser test fixtures. The production browser bundle scan found none of the checked development credential or database URL patterns.

**Production measurements.** Three fresh Edge 158.0.4370.33 browser contexts per case, 1440 × 900, unthrottled loopback, Windows 11 Home, Intel Core i5-8250U, 8 GiB RAM, Node 26.13.1. The table gives medians. Ready time ends when the browser test finds a registry row. INP covers scripted sorting, filtering and opening details. Each screen transferred 164,803 bytes of JavaScript. The two larger datasets were supplied by the browser test harness.

| Layout and dataset | Page load | Registry ready | LCP | INP | CLS |
| --- | ---: | ---: | ---: | ---: | ---: |
| Coordinator, 4 live | 296 ms | 509 ms | 256 ms | 80 ms | 0.00009 |
| Ward, 4 live | 299 ms | 592 ms | 232 ms | 80 ms | 0.01158 |
| Administrator, 4 live | 247 ms | 426 ms | 208 ms | 64 ms | 0.00574 |
| Ward, 100 synthetic fixtures | 218 ms | 381 ms | 176 ms | 64 ms | 0.09257 |
| Ward, 5,000 synthetic fixtures | 304 ms | 611 ms | 252 ms | 80 ms | 0.09257 |

Reproduce with `npm run bench -- --layouts` against the running production build and synthetic backend. The benchmark writes raw readings to the local file `artifacts/layouts-performance.json`. The measurements cover a single workstation and browser.

The four screenshots show the [coordinator](artifacts/coordinator.png), [ward tablet](artifacts/ward.png), [administrator wall display](artifacts/administrator.png) and [administrator during a real outage](artifacts/administrator-offline.png).

From the layout PR checkout, list the changed files with `git diff --name-status 24ff5c9...HEAD -- applications/dev-console`.

## Original console reviewed on 24 November 2026

**Ready for local founder review.** The prototype lives in `harmonycare-platform/applications/dev-console/` on `feature/ui-console`.

## Delivered

Four statically rendered Next.js App Router screens share a responsive shell, light and dark themes, and harmonyCare design tokens. The interactive views cover Overview, Resource registry, Journal monitor, and System status. The registry supports search, type and lifecycle filters, sortable columns, 25-row pages, and keyboard-accessible resource details. Journal monitor shows the full head hash and describes the startup-verification inference. System status shows the actual responses for each read and provides local startup guidance.

The runtime integration connects `GET /healthz`, `GET /v0/journal/head`, and `GET /v0/profiles/hospital/ops/resources`. The verified milestone router uses the profile-scoped registry path. The browser connects to the single local Next.js handler. The development authorization header stays on the Next.js server.

## Verification on 24 November 2026

| Check | Result |
| --- | --- |
| Clean dependency installation | Passed. `npm ci` reproduced the Windows dependency tree from the lockfile and local package cache. |
| Strict TypeScript and Next.js route type generation | Passed |
| ESLint with zero warnings | Passed |
| Next.js production build | Passed. Four static pages and one dynamic API handler. |
| Local development startup | Passed. The localhost page and the integration handler returned HTTP 200. The handler returned the real registry and Journal. |
| Playwright component suite | 7 passed. Covered loading, empty results, sorting, filtering, pagination, keyboard focus and dialog behavior, stale state, denial, timeout, database degradation, and a failed Next.js check. |
| Playwright live Rust integration | 3 passed. Compared all three real reads, observed both real HTTP 403 responses, verified known-head registry skipping, checked method, actor and local-origin restrictions, and observed browser requests without development authorization. |
| Responsive and automated accessibility | Passed. Edge at 1,440, 768 and 390 CSS pixels. Axe reported zero violations on the light and dark Overview and the open dark registry dialog. |
| Production browser asset scan | Passed. Found no upstream loopback URL, development authorization header marker, database configuration marker, or test fixture marker in static assets. |
| Live Rust stop and restart | Passed. An open tab at `http://localhost:3000` showed API offline, retained the four-resource count with a stale label and its last successful refresh time, and recovered on the next successful poll after restart. |
| Repository boundary and source ownership | Passed. The platform checker reported zero violations and zero advisories across 104 source worktree files and 72 index entries. Git reported no changes to tracked files. |

The live database returned four synthetic resources and Journal sequence 5. The full 64-character head matched the Rust API response. The fixture suite covered PostgreSQL degradation and timeouts. The live restart stopped only the Rust process started from the UI worktree.

## Production performance

Windows 11 Home x64, Intel Core i5-8250U at 1.60 GHz, eight logical processors and 8 GiB RAM. Node v26.13.1, npm 11.20.0, headless Edge 158.0.4370.33, 1440 × 900 CSS pixels, unthrottled loopback. Rust ran in WSL Ubuntu. Each row is the median of three page loads in fresh browser contexts.

| View and source | Load event | Data visible | LCP | Lab INP | CLS | JavaScript transferred |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Overview, live 4 records | 252 ms | 401 ms | 196 ms | 24 ms | 0.0001 | 149,180 B |
| Registry, live 4 records | 201 ms | 374 ms | 152 ms | 64 ms | 0.0008 | 163,984 B |
| Registry, 100 synthetic fixture records | 217 ms | 372 ms | 188 ms | 64 ms | 0.0263 | 163,984 B |
| Registry, 5,000 synthetic fixture records | 192 ms | 403 ms | 164 ms | 48 ms | 0.0263 | 163,984 B |

The lab measured the first contentful paint, load event and JavaScript through browser performance entries. JavaScript transfer is the sum of `transferSize` for Next.js scripts. Data-visible timing includes Playwright's wait for the connected indicator or first registry row. The library reported LCP, INP and CLS from scripted sessions. The 100- and 5,000-record payloads were injected by the benchmark browser at the local console response boundary. Those runs measure the frontend under larger payloads. Only the four-record runs include the real Rust and PostgreSQL request path.

Median Playwright action-to-result times for sort, filter and open-details were 66, 27 and 101 ms with four records, 81, 33 and 92 ms with 100 records, and 70, 24 and 76 ms with 5,000 records. Manual refresh took a median 137 ms in the live Overview runs. These timings include browser automation overhead. See [raw measurements](artifacts/performance.json), [desktop Overview](artifacts/overview.png), [dark tablet registry](artifacts/registry-tablet.png), and [live offline state](artifacts/backend-offline.png). These generated artifacts are local and ignored by Git.

## Limitations

The v0 resource endpoint returns the full registry. Table rendering is bounded to 25 rows, while payload size and client-side processing still scale with registry size. Larger PostgreSQL-backed registries and field performance have yet to be measured. The contract parser reports an unexpected response for sequence integers outside JavaScript's safe integer range. Identity is a local development role adapter. The Journal exposes a head and startup verification behavior. Independent chain verification and Journal history require separate backend capabilities. This slice required no Rust or API contract changes.

Windows-hosted Next.js and WSL-hosted Rust were exercised. The README also covers running Next.js inside WSL.

## Git and source inventory

The frontend was initially tested in a linked worktree based on the verified Core milestone commit `0f0824facd96f6e49baff336ef5a1a112468699c`. The founder approved a local frontend commit and consolidation into the original `harmonycare-platform` checkout. See the [startup guide](README.md).

All source files below were created relative to `applications/dev-console/`. Exact direct dependency versions are in [package.json](package.json), with the complete resolved dependency tree in [package-lock.json](package-lock.json).

```text
.gitignore
README.md
VALIDATION.md
app/api/console/route.ts
app/globals.css
app/journal/page.tsx
app/layout.tsx
app/page.tsx
app/resources/page.tsx
app/system/page.tsx
components/chrome.tsx
components/console-state.tsx
components/monitor.tsx
components/page-heading.tsx
components/registry.tsx
components/ui.tsx
eslint.config.mjs
lib/backend.ts
lib/contract.ts
lib/parse.ts
next.config.ts
package-lock.json
package.json
playwright.config.ts
playwright.live.config.ts
postcss.config.mjs
scripts/next.mjs
tests/benchmark.mjs
tests/console.spec.ts
tests/fixtures.mjs
tests/live.spec.ts
tsconfig.json
```
