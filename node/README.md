# Node

Classification: SHARED_ENGINEERING

`harmonycare-node` assembles one development process from the Core (`core/`) and the profiles it compiles in (`profiles/`). It holds:

- `src/lib.rs`: the compiled-in profiles and the synthetic development actors. Their ids start with `synthetic-`, and they represent no real person.
- `src/main.rs`: the `harmonycare-node` binary, with the subcommands `serve`, `verify-journal` and `rebuild-projections`.
- `tests/`: end-to-end tests against throwaway PostgreSQL databases.

This crate contains no Core or profile logic. It is development-only: there is no production identity provider or policy engine, so a non-development configuration refuses to start. See `core/README.md` for how to run it.
