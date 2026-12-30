# Local Development Infrastructure

Local-only development and test infrastructure. It must use pinned, reviewable inputs and contain no production credentials, hosted-service dependency, remote publication step, or institutional data.

| Path | Purpose |
| :--- | :--- |
| `dev/harmonyCare-dev.ps1` | Runs the Core slice's checks, tests and server in WSL Ubuntu against the local PostgreSQL container. It reads the database password from the container at run time and stores nothing. See `core/README.md`. |
