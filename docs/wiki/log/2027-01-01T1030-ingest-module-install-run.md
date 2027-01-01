## [2027-01-01] ingest | fps module install can run the test of the module

- `fps module install DIR --run` checks, uploads, places the module, runs `NAME-test.yaml`, and exits by the outcome of the run. It needs a controller on this computer.
- Checked with a download layout, `fps up`, and a new module as a normal user: install, then `--bump --run` after an edit. Each run had 64 of 64 sessions, and the exit code was 0.
- Updated [CLI](../CLI.md), [Module Development](../Module-Development.md), and `modules/AGENTS.md`.
