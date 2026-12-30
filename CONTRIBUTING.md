# Contributing

Classification: SHARED_ENGINEERING

- Implement only approved requirements and contracts.
- Do not invent unspecified external interfaces or claim planned capabilities are built.
- Record unresolved mechanics in `docs/decisions/open-decisions.md` instead of resolving them by assumption.
- Keep institutional sovereignty, local-first operation, safety, privacy, and supply-chain requirements intact.
- Coordinate every public contract change with `harmonycare-engineering`.
- Add tests proportionate to safety and security impact.
- Never commit secrets, patient data, canonical sources, Evidence Registers, or founder-vault material.
- Run `tools/verify-boundary.ps1` before requesting review, and enable the local hooks with `git config core.hooksPath tools/git-hooks`.
- Do not configure remotes or publish without founder authorization.
