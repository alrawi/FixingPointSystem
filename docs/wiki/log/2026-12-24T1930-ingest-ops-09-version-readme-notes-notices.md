## [2026-12-24] ingest | OPS-09: version 1.0.0, README, changelog, release notes, and third party notices

- The agent, the Python package, and a new `fps --version` flag report 1.0.0. The engine and the modules change by the version string only.
- `contracts/CHANGELOG.md` has one section for the contracts of v1. The entry files stay under `contracts/changes/`, because the contracts README and older changelog sections link to them.
- `docs/release/v1.0.0.md` holds the release notes. Its install steps ran from files built as `release.yml` builds them, as a user without privileges, with the static agent. The web UI step was not run.
- `tools/release/third_party_notices.py` writes the notices of third party code for the agent, the controller, the command line tool, and the UI.

## Shared page notes

For `docs/wiki/Operations.md`, section What a release holds, add this row: `fps-notices-<agent, controller, cli, ui>-<version>.txt`, made by `tools/release/third_party_notices.py`, which fails when a dependency has no licence text.

Findings that no page of this package records:

- A module archive of `release.yml` holds `<name>/`, and `POST /v1/modules` refuses it with `no manifest.yaml at the archive root`.
- The default URL of `fps` is `https://localhost:8443`, and the controller serves plain HTTP.
- `fps run start` without `--agent` answers 409 `no agents for the run` when no agent is reserved, although `fps config validate` says that one agent is available.
- A port location over `lo` is refused, and the example tests under `contracts/examples/tests/` name `local/lo`.
- With the kernel backend the pool addresses must be local addresses of the agent host, or the run fails with `bind failed`.
- A run report says `Engine: 0.2.0` for agents of version 1.0.0.
- `fps-agent` has no `--version` flag. `fps-agent capabilities` prints `agent_version`.
