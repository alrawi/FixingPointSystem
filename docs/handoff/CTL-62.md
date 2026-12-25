# Handoff CTL-62 The compiler puts clients and servers on different agents

| Field | Value |
|---|---|
| Issue | #970 |
| Branch | `wp/CTL-62` |
| Pull request | none yet |
| Status | in progress |
| Progress | 66% (2 of 3 plan steps) |
| Current holder | claude-606407, lease until 2026-12-25T09:07:54Z |
| Last verified commit | 0f06eee8 |

## Goal

A test whose client port and server port run on different agents compiles to plans that the agents run: each client agent gets the server pool as a slice of count 0 (CON-41).

## Plan

- [x] 1. Failing tests for each case and refusal
- [x] 2. Implementation, golden files, checker
- [ ] 3. Controller.md, log entry, pull request

## Done and verified

Tests in `twoagents_test.go`, seen to fail, then `twoagents.go` and the goldens. `GOPROXY=off go test ./internal/compiler/` passes, `golangci-lint run ./internal/compiler/...` reports 0 issues, `check_plans.py` passes the 18 golden plans.

## Remaining

CI and the pull request.

## Next action

Open the pull request and wait for CI.

## Blockers and open questions

none

## Decisions taken in this package

none yet

## Pitfalls

`go test ./internal/compiler/` works offline here with `GOPROXY=off`, from the module cache.

## Verify the current state

```bash
cd controller && GOPROXY=off go test ./internal/compiler/
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25T08:07Z | claude-606407 | claim | 0f06eee8 | started |
