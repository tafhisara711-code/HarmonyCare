# Core

Classification: SHARED_ENGINEERING

Rust code for the harmonyCare Core: the parts every institution shares (TPS §5.1, P1). It is a **development-only slice**, defined in [PDR-0003](../docs/decisions/0003-first-core-vertical-slice.md) and amended by [PDR-0004](../docs/decisions/0004-milestone-1-review-corrections.md) (both Proposed). It runs on synthetic data, on a loopback address, in the `development` environment only. It is not production software, makes no compliance claim, and does not change any Evidence Register status.

## Layout

| Crate | Path | Contents |
| :--- | :--- | :--- |
| `harmonycare-domain` | `core/domain` | Pure Core logic with no I/O: `journal` (K1), `policy` (K3), `identity` (K4), `engine` (K5), `naming` (TPS §7.3 R3) |
| `harmonycare-runtime` | `core/runtime` | Core runtime library: PostgreSQL storage and migrations 0001-0999, K5 orchestration, projection machinery, audit, HTTP API, configuration, telemetry, and the `Profile` seam |
| `harmonycare-hospital-ops-registry` | `profiles/hospital/ops-registry` | The NovaOps ops-registry profile (TPS §14.3): commands, events, projection, migrations 1001-1999, default K3 rules, read route |
| `harmonycare-node` | `node` | Assembly: compiled-in profiles, synthetic development actors, the `harmonycare-node` binary, end-to-end tests |

The Core names no profile concept. Profiles plug in through `harmonycare_runtime::profile::Profile`, and may only emit events inside their own namespace.

## Request flow

```text
HTTP request (local, /v0)
  -> K4  identify the actor               DevIdentityAdapter: development only, checks no secret
  -> K5  look up the command; the owning profile decodes it
  -> K3  policy decision, deny by default  DevRolePolicy: development only, not DG-POL-01
  -> K5  action-class gate (A0 and A1 only), validation
  -> one PostgreSQL transaction:
       lock Journal head -> idempotency check -> profile decides against current state
       -> K1 append (hash-chained) -> every projection updated
       -> command receipt -> K3 audit record -> commit
  -> projections served by profile read routes
  K12 structured tracing to stderr throughout (local only)
```

Startup fails closed. It refuses any non-development environment, a command catalogue in which an A1 command declares no compensation, a Journal owned by another institution (S1), and a broken hash chain. Slice-1 events in the legacy envelope are upcast on read; their stored bytes never change.

## Prerequisites

- Windows with WSL and an `Ubuntu` distribution (the supported environment, OD-016), or any Linux host.
- In that Linux environment: `rustup` (the pinned 1.100.0 toolchain installs from `rust-toolchain.toml`) and `gcc`.
- PostgreSQL 17 on `127.0.0.1:5432`. On the reference workstation it is the Podman container `harmonycare-postgres` with the database `harmonycare_dev`.

Native Windows builds are not supported: Smart App Control blocks the unsigned build-script executables that cargo compiles (OS error 4551), and it stays enabled.

## Run it (Windows, from the repository root)

`infrastructure/dev/harmonyCare-dev.ps1` reads the database password from the `harmonycare-postgres` container at run time and passes it to the WSL process only. Nothing secret is written to disk.

```text
powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 check                # rustfmt + clippy -D warnings
powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 test                 # all tests; needs PostgreSQL
powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 serve                # API on http://127.0.0.1:8080
powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 verify-journal
powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 rebuild-projections
```

The integration tests create and drop their own `harmonycare_test_<uuid>` databases and never touch `harmonycare_dev`. `serve`, `verify-journal` and `rebuild-projections` use `harmonycare_dev`. Stop `serve` with Ctrl+C, or with `wsl -d Ubuntu -- pkill -TERM -x harmonycare-node`.

## Run it (Linux, directly)

```text
export HARMONYCARE_ENV=development
export HARMONYCARE_INSTITUTION_ID=synthetic-hospital.example.org
export HARMONYCARE_DATABASE_URL='postgres://<user>:<password>@127.0.0.1:5432/harmonycare_dev'
export HARMONYCARE_TEST_DATABASE_URL="$HARMONYCARE_DATABASE_URL"    # role must be allowed to CREATE DATABASE
export CARGO_TARGET_DIR="$HOME/.cache/harmonycare/target"      # keep build output outside the repository
cargo test --locked --workspace
cargo run --locked -p harmonycare-node --bin harmonycare-node -- serve
```

Keep credentials in your shell session or a secrets manager, never in a file inside this repository: `tools/verify-boundary.ps1` rejects `.env` files.

| Variable | Required | Meaning |
| :--- | :--- | :--- |
| `HARMONYCARE_ENV` | yes | Must be `development`. `production` and anything else refuse to start. |
| `HARMONYCARE_DATABASE_URL` | yes | PostgreSQL URL. Never logged. |
| `HARMONYCARE_INSTITUTION_ID` | yes | The institution that owns this Journal: 3 to 128 characters of `a-z 0-9 . -`. The first start binds the database to it; a later start with a different ID is refused (S1). |
| `HARMONYCARE_BIND` | no | Default `127.0.0.1:8080`. Must be a loopback address. |
| `HARMONYCARE_LOG` | no | `tracing` filter, default `info`. |
| `HARMONYCARE_LOG_FORMAT` | no | `json` for one JSON object per line. |
| `HARMONYCARE_TEST_DATABASE_URL` | tests only | Server on which tests create throwaway databases. |

## API

The full reference, with captured request and response examples and every error code, is [`docs/api/local-api-v0.md`](../docs/api/local-api-v0.md). Frontend integration guidance is in [`FRONTEND_HANDOFF.md`](../FRONTEND_HANDOFF.md).

| Method and path | Purpose |
| :--- | :--- |
| `GET /healthz` | Liveness and database reachability. No credential. |
| `POST /v0/commands` | Submit a command. Current commands: `profile.hospital.ops.resource.register` and `profile.hospital.ops.resource.retract` (A1). |
| `GET /v0/journal/head` | Journal head: sequence and chain hash. |
| `GET /v0/profiles/hospital/ops/resources` | The resource registry projection. |

The synthetic actors are:

- `synthetic-ops-coordinator`: registry editor and viewer, Journal reader;
- `synthetic-ward-viewer`: registry viewer, Journal reader;
- `synthetic-unassigned`: no roles.

The credential is `Authorization: Bearer dev-actor:<actor>`. It identifies an actor and proves nothing.

All paths, fields and codes are provisional (OD-013, OD-015). No client outside this repository may depend on them.

## Reset the development database

The Journal is append-only by design. To start over with synthetic data, drop and recreate the database. This is irreversible, and the founder decides when to do it:

```text
podman exec harmonycare-postgres dropdb -U harmonycare --force harmonycare_dev
podman exec harmonycare-postgres createdb -U harmonycare harmonycare_dev
```

## Not built yet

Not yet built:

- production identity (NovaCard, AL1-AL5) and the DG-POL-01 policy engine;
- purposes beyond `operations`, lawful basis and directives;
- approval events for A2 and above (WP-06);
- event signatures, per-subject encryption and erasure;
- the K9 attestation log and checkpoints, and the outbox;
- K6, K7, K8, and K11 packaging of profiles (OD-017);
- metrics and SLOs, an OpenAPI description, and TLS;
- partition drills (H-REL-01) and export (S5).

See PDR-0003, PDR-0004 and the open decisions.
