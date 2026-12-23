## [2026-12-23] ingest | QA-17, first part: the multi agent stage of Gate 3 runs the shipped build, and older figures carry a note

- `make build-qa-gate3` and the `qa-gate3` workflow build the static musl agent of `release.yml` for the stage `multiagent`, which refuses another build and records the target and the allocator. Until now the stage ran a debug build of the host.
- `tests/gates/gate3/results/` and `bench/qa06/results/` hold a note: the figures up to 2026-12-23 are of a glibc build that does not ship. No figure is changed.
- Open: the run of record of the T1 stage on fps-qa06 with the shipped build, at one commit of main with the other three stages.

## Shared page notes

none
