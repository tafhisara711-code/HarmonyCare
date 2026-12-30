# harmonyCare Platform

Classification: SHARED_ENGINEERING

Planned private repository: `harmonyCare/harmonycare-platform`.

This is a minimal source workspace for the Rust-based harmonyCare Core, Linux-based harmonyCare OS, harmonyCare Shell, healthcare applications, shared contracts, tests, and local infrastructure.

The only product code is a development-only first Core slice: the Core in `core/`, the hospital ops-registry profile in `profiles/`, and the `harmonycare-node` process in `node/`. It runs on synthetic data and is defined by [PDR-0003](docs/decisions/0003-first-core-vertical-slice.md) as amended by [PDR-0004](docs/decisions/0004-milestone-1-review-corrections.md) (both Proposed); see `core/README.md`. Neither it nor the rest of this scaffold implies validated capability, an approved API design, regulatory approval, or a completed architecture decision. Evidence Register build states change only through the founder.

The platform must follow approved engineering contracts and the founder-controlled canonical TPS. Chapter 6 currently specifies a bootc, bootable-OCI architecture on an Enterprise Linux 10 family base, with AlmaLinux OS 10 as the production default and customer-managed hosting supported. Detailed mechanics remain governed design work.

No remote may be configured and no push may occur without explicit founder approval.
