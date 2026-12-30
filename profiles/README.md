# Profiles

Classification: SHARED_ENGINEERING

Operating Profiles specialise the harmonyCare Core for one type of institution (TPS §13.1). A profile never forks the Core. It plugs in through `harmonycare_runtime::profile::Profile` and contributes, inside its own namespace (TPS §7.3 R3):

- commands with their action classes and declared compensations;
- the events those commands append;
- Journal projections and their tables;
- migrations, in a version range reserved for the profile (1000 and above);
- a role catalogue and default K3 rules;
- read routes.

| Profile crate | Path | Namespace | Migrations | Status |
| :--- | :--- | :--- | :--- | :--- |
| `harmonycare-hospital-ops-registry` | `hospital/ops-registry` | `profile.hospital` | 1001-1999 | Development only (PDR-0004) |

Profiles are compiled into the `harmonycare-node` binary for now. Packaging them as signed K11 packages that institution policy admits (TPS §5.6) is open: OD-017.
