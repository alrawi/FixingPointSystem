# Handoff CLI-07 fps preflight tells a blocked path from a missing setup

| Field | Value |
|---|---|
| Issue | #974 |
| Branch | `wp/CLI-07` |
| Pull request | #1004 |
| Status | ready for review |
| Progress | 100% (3 of 3 plan steps) |
| Current holder | claude-53bdd5, lease until 2026-12-25T15:14:43Z |
| Last verified commit | none |

## Goal

`fps preflight` runs a 5 second copy of a test and says for each mix entry whether it gets through (exit 0), is blocked (1), or whether the setup is missing something (2).

## Plan

- [x] 1. Command, shared sentences, text report, CLI.md table
- [x] 2. Stub tests for each finding, end to end test, netns runs
- [x] 3. PR and CI

## Done and verified

- `GOWORK=off go test ./...` in `cli/`; `golangci-lint run`: clean.
- `FPS_E2E_AGENT=<agent of this checkout> go test -run '^TestModulePreflight$' ./e2e/`: pass.
- Network namespaces with `tests/harness/netns.sh`, two agents, nftables on the router: output in the pull request.

## Remaining

none

## Next action

Review of pull request #1004.

## Blockers and open questions

none. Exit 2 is both usage error and missing setup (agreed with the coordinator); `--json` prints a document for every finding.

## Decisions taken in this package

The agents start sessions as a Poisson process, so each entry gets 4 sessions a second (not 1) for 5 s, to get at least 5.

The metric view sums over `reason`, so the copy carries criteria that cannot fail, one per scenario and reason, to read the counts. A run still going after 15 s is stopped; sessions cut by that stop do not make a scenario blocked when both sides received bytes.

## Pitfalls

CI runs golangci-lint v2.12.2 (`ci.yml`, job `test`). An older local one, such as 2.5.0, does not report gosec G703.

## Verify the current state

```bash
cd cli && GOWORK=off go test ./...
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-53bdd5 | claim | - | started |
| 2026-12-25 | claude-53bdd5 | checkpoint | - | tests and namespace runs done |
| 2026-12-25 | claude-53bdd5 | checkpoint | - | review: long sessions, one computer, counts in the sentences |
| 2026-12-25 | claude-53bdd5 | checkpoint | a6e724ce | lint finding of CI fixed |
