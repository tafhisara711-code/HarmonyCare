# Local API v0: reference

Classification: SHARED_ENGINEERING

The HTTP API of the development node (`harmonycare-node`), as built at Milestone 1. **Provisional and platform-internal:** paths, fields and codes are not an admitted contract (OD-008, OD-015). They may change, and no client outside this repository may depend on them. Development only: synthetic data, loopback address, development identity.

Every example below was captured from a running node on 2026-11-24, against the synthetic `harmonycare_dev` database. JSON bodies are pretty-printed here; the server sends compact JSON, and object key order is not significant.

## Basics

| Item | Value |
| :--- | :--- |
| Base URL | `http://127.0.0.1:8080`. From Windows this also works, through WSL localhost forwarding. The node refuses any non-loopback bind address. |
| Start | `powershell -NoProfile -ExecutionPolicy Bypass -File infrastructure/dev/harmonyCare-dev.ps1 serve` (see `core/README.md`) |
| Request body | JSON, at most 64 KiB, with `Content-Type: application/json` |
| Identity | `Authorization: Bearer dev-actor:<actor-id>`. Every route except `/healthz` requires it. |
| Response header | Every response carries `x-harmonycare-environment: development; synthetic data only; not for clinical or production use` |
| CORS | None. A CORS preflight (`OPTIONS`) gets `405`, and no `Access-Control-*` header is sent. Browser clients must use a same-origin development proxy. |
| Times | RFC 3339, UTC, microsecond precision, for example `2026-11-24T09:11:58.039889Z` |
| Identifiers | UUIDs as lower-case hyphenated strings |

## Development identity

`dev-actor:<id>` identifies one synthetic actor. It is not authentication: no secret is checked. It exists only in the `development` environment, and is recorded as assurance `development_unverified`.

| Actor id | Roles | Can |
| :--- | :--- | :--- |
| `synthetic-ops-coordinator` | `profile.hospital.ops.registry.editor`, `profile.hospital.ops.registry.viewer`, `core.journal.reader` | Register and retract resources; read resources and the Journal head |
| `synthetic-ward-viewer` | `profile.hospital.ops.registry.viewer`, `core.journal.reader` | Read resources and the Journal head |
| `synthetic-unassigned` | (none) | Nothing except `/healthz` (useful for testing 403) |

Every identified read and write produces an audit record. Requests without an identified actor are logged only.

## Endpoints

| Method and path | Auth | Purpose |
| :--- | :--- | :--- |
| `GET /healthz` | none | Liveness and database reachability |
| `GET /v0/journal/head` | `core.journal.reader` | Journal head: last sequence and chain hash |
| `GET /v0/profiles/hospital/ops/resources` | `profile.hospital.ops.registry.viewer` or `.editor` | The resource registry |
| `POST /v0/commands` | per command | Submit a command (write) |

### `GET /healthz`

```http
GET /healthz HTTP/1.1
```

```http
HTTP/1.1 200 OK
content-type: application/json
x-harmonycare-environment: development; synthetic data only; not for clinical or production use

{
  "database": "reachable",
  "environment": "development",
  "institution_id": "synthetic-hospital.example.org",
  "status": "ok"
}
```

`503` with `"status": "degraded"` and `"database": "unreachable"` when PostgreSQL cannot be reached.

### `GET /v0/journal/head`

```http
GET /v0/journal/head HTTP/1.1
Authorization: Bearer dev-actor:synthetic-ward-viewer
```

```http
HTTP/1.1 200 OK
content-type: application/json

{
  "hash": "09b9caf5c56dbfdd9320f2b0f186c4cef55d34a9f721147d1b66dfe6fa08a9da",
  "institution_id": "synthetic-hospital.example.org",
  "sequence": 5
}
```

| Field | Type | Meaning |
| :--- | :--- | :--- |
| `institution_id` | string | The institution that owns and alone writes this Journal (S1) |
| `sequence` | integer ≥ 0 | Number of committed events; 0 for an empty Journal |
| `hash` | 64 hex characters | Chain value after the last event; all zeros for an empty Journal |

The node verifies the whole chain at startup and refuses to serve if verification fails. A successful response therefore implies a verified chain as of startup, plus everything the node has appended since.

### `GET /v0/profiles/hospital/ops/resources`

```http
GET /v0/profiles/hospital/ops/resources HTTP/1.1
Authorization: Bearer dev-actor:synthetic-ward-viewer
```

```http
HTTP/1.1 200 OK
content-type: application/json

{
  "as_of_sequence": 5,
  "resources": [
    {
      "display_name": "Synthetic OR-01",
      "journal_sequence": 1,
      "kind": "operating_room",
      "local_id": { "namespace": "synthetic.example.org", "value": "OR-01" },
      "registered_at": "2026-11-23T22:49:52.372407Z",
      "registered_by": "synthetic-ops-coordinator",
      "resource_id": "b5b1e94a-6542-4742-9ba0-5fb7746c12e4",
      "retraction": null,
      "status": "active",
      "valid_from": "2026-11-23T22:49:52.372398Z"
    },
    {
      "display_name": "Synthetic Infusion Pump 1",
      "journal_sequence": 4,
      "kind": "equipment",
      "local_id": { "namespace": "synthetic.example.org", "value": "EQ-01" },
      "registered_at": "2026-11-24T09:11:58.039889Z",
      "registered_by": "synthetic-ops-coordinator",
      "resource_id": "58a960b3-de93-449e-a2da-e471c738e14d",
      "retraction": {
        "journal_sequence": 5,
        "reason": "entered_in_error",
        "retracted_at": "2026-11-24T09:12:12.209180Z",
        "retracted_by": "synthetic-ops-coordinator"
      },
      "status": "retracted",
      "valid_from": "2026-11-24T09:11:58.039889Z"
    }
  ]
}
```

The captured response held five resources, OR-01, OR-02, BED-07 and EQ-01 among them; two are shown. Resources are ordered by `journal_sequence`, ascending.

| Field | Type | Meaning |
| :--- | :--- | :--- |
| `as_of_sequence` | integer | Journal sequence the registry reflects. It equals the Journal head, because the projection is updated in the same transaction as each append. |
| `resource_id` | UUID | The Core's identifier |
| `kind` | `operating_room` \| `bed_space` \| `equipment` | Resource kind |
| `local_id` | `{namespace, value}` | The institution's own identifier. Unique among `active` resources. |
| `display_name` | string, 1-120 characters | Human-readable name (synthetic) |
| `status` | `active` \| `retracted` | Registry lifecycle. A retracted registration stays listed. |
| `valid_from` | time | When the registration became true (valid time) |
| `registered_at` | time | When the Journal recorded it (record time) |
| `registered_by` | actor id | Who registered it |
| `journal_sequence` | integer | Journal sequence of the registration |
| `retraction` | `null` or object | Set when `status` is `retracted`: `reason` (`entered_in_error` \| `duplicate_registration`), `retracted_at`, `retracted_by`, `journal_sequence` |

### `POST /v0/commands`

Every write is a command with a client-generated `command_id` (a UUID that is not nil). The `command_id` is the idempotency key: resending the same command has no further effect.

```http
POST /v0/commands HTTP/1.1
Authorization: Bearer dev-actor:synthetic-ops-coordinator
Content-Type: application/json

{
  "command_id": "3f2a8c1e-5b7d-4e2a-9c41-0d6b8e1f2a01",
  "type": "profile.hospital.ops.resource.register",
  "body": {
    "kind": "equipment",
    "local_id": { "namespace": "synthetic.example.org", "value": "EQ-01" },
    "display_name": "Synthetic Infusion Pump 1"
  }
}
```

```http
HTTP/1.1 201 Created
content-type: application/json

{
  "outcome": "accepted",
  "receipt": {
    "command_id": "3f2a8c1e-5b7d-4e2a-9c41-0d6b8e1f2a01",
    "first_sequence": 4,
    "last_sequence": 4,
    "result": { "resource_id": "58a960b3-de93-449e-a2da-e471c738e14d", "status": "active" }
  }
}
```

Sending exactly the same request again gives `200 OK` with `"outcome": "replayed"` and the identical receipt. Nothing new is written.

| Command `type` | Class | Body | Result |
| :--- | :--- | :--- | :--- |
| `profile.hospital.ops.resource.register` | A1 | `kind`, `local_id {namespace: a-z 0-9 . - (1-64), value: printable ASCII without spaces (1-64)}`, `display_name` (1-120 characters, no control characters, no leading or trailing spaces) | `{resource_id, status: "active"}` |
| `profile.hospital.ops.resource.retract` | A1 | `resource_id`, `reason` (`entered_in_error` \| `duplicate_registration`) | `{resource_id, status: "retracted"}` |

Retraction compensates a registration (TPS §9.3). It is allowed only while the registration is `active` and inside its reversibility window, 24 hours from `registered_at` by default. It frees the local identifier.

```http
POST /v0/commands HTTP/1.1
Authorization: Bearer dev-actor:synthetic-ops-coordinator
Content-Type: application/json

{
  "command_id": "3f2a8c1e-5b7d-4e2a-9c41-0d6b8e1f2a03",
  "type": "profile.hospital.ops.resource.retract",
  "body": { "resource_id": "58a960b3-de93-449e-a2da-e471c738e14d", "reason": "entered_in_error" }
}
```

```http
HTTP/1.1 201 Created

{
  "outcome": "accepted",
  "receipt": {
    "command_id": "3f2a8c1e-5b7d-4e2a-9c41-0d6b8e1f2a03",
    "first_sequence": 5,
    "last_sequence": 5,
    "result": { "resource_id": "58a960b3-de93-449e-a2da-e471c738e14d", "status": "retracted" }
  }
}
```

## Errors

Every error except `404` and `405` has this body:

```json
{ "error": { "code": "policy.missing_role", "message": "denied by dev-role-policy/0.2.0: the actor holds none of the roles this action requires" } }
```

`code` is stable within `v0`; branch on it. `message` is for people and may change. A refused request changes no institutional state. Refusals from identified actors are audited.

| Status | `code` | When (captured example) |
| :--- | :--- | :--- |
| 400 | `request.malformed_envelope` | Body is not JSON: `"Failed to parse the request body as JSON: key must be a string at line 1 column 2"` |
| 401 | `auth.missing_credential` | No `Authorization` header. The response also carries `www-authenticate: Bearer`. |
| 401 | `auth.malformed_credential` | Not `Bearer dev-actor:<id>`, for example `Basic abc` |
| 401 | `auth.unknown_actor` | `dev-actor:synthetic-nobody` |
| 403 | `policy.missing_role` | `synthetic-ward-viewer` submits a command; `synthetic-unassigned` reads resources |
| 403 | `policy.no_matching_rule`, `policy.action_class_not_permitted`, `policy.purpose_not_permitted` | Deny by default; not reachable with the current rules |
| 404 | (no body) | Unknown path |
| 405 | (no body) | Wrong method, for example `DELETE /v0/journal/head`; includes `allow: GET,HEAD` |
| 409 | `precondition.local_id_in_use` | Registering `OR-01` while an active `OR-01` exists |
| 409 | `precondition.resource_not_found` | Retracting an unknown `resource_id` |
| 409 | `precondition.resource_not_active` | Retracting twice: `"resource 58a960b3-... is already retracted"` |
| 409 | `precondition.reversal_window_closed` | Retracting after the window |
| 409 | `command.idempotency_key_reused` | Same `command_id`, different content |
| 413 | `request.too_large` | Body over 64 KiB |
| 415 | `request.malformed_envelope` | Missing `Content-Type: application/json` |
| 422 | `request.malformed_envelope` | Valid JSON, but not the envelope `{command_id, type, body}` |
| 422 | `command.unknown_type` | `"profile.hospital.ops.resource.delete"` |
| 422 | `command.malformed_body` | Unknown or mistyped field: ``"unknown field `patient_id`, expected one of `kind`, `local_id`, `display_name`"`` |
| 422 | `command.invalid_command_id` | Nil UUID |
| 422 | `command.invalid_local_id_namespace`, `command.invalid_local_id_value`, `command.invalid_display_name` | Field rules above |
| 422 | `engine.approval_unavailable` | An A2 to A5 command (none exists yet) |
| 500 | `internal.store_error` | Storage failure. The transaction rolled back, and the command may be retried with the same `command_id`. |
| 503 | (`/healthz` only) | Database unreachable |

## Not in v0

Not in v0:

- pagination or filtering (the registry returns every resource);
- Journal event listing;
- audit-trail reads;
- push notifications;
- an OpenAPI document;
- CORS;
- TLS;
- real authentication.

See `core/README.md`, PDR-0004 and OD-015.
