# Handoff CLI-07 fps preflight tells a blocked path from a missing setup

| Field | Value |
|---|---|
| Issue | #974 |
| Branch | `wp/CLI-07` |
| Pull request | not opened |
| Status | in progress |
| Progress | 33% (1 of 3 plan steps) |
| Current holder | claude-53bdd5, lease until 2026-12-25T15:14:43Z |
| Last verified commit | none |

## Goal

`fps preflight` runs a 5 second copy of a test and says for each mix entry whether it gets through (exit 0), is blocked (1), or whether the setup is missing something (2).

## Plan

- [x] 1. Command, shared sentences, text report, CLI.md table
- [ ] 2. Stub tests for each finding, end to end test, netns runs
- [ ] 3. PR and CI

## Done and verified

`GOWORK=off go build ./... && go vet ./internal/...` in `cli/`: clean.

## Remaining

Steps 2 and 3.

## Next action

Write `cli/internal/fpscli/preflight_test.go`.

## Blockers and open questions

none. Exit 2 is both usage error and missing setup (agreed with the coordinator); `--json` prints a document for every finding.

## Decisions taken in this package

The agents start sessions as a Poisson process, so each entry gets 4 sessions a second (not 1) for 5 s, to get at least 5.

## Pitfalls

none

## Verify the current state

```bash
cd cli && GOWORK=off go test ./...
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-53bdd5 | claim | - | started |
