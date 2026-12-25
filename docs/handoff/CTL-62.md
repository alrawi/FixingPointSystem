# Handoff CTL-62 The compiler puts clients and servers on different agents

| Field | Value |
|---|---|
| Issue | #970 |
| Branch | `wp/CTL-62` |
| Pull request | none yet |
| Status | in progress |
| Progress | 0% (0 of 3 plan steps) |
| Current holder | claude-606407, lease until 2026-12-25T09:07:54Z |
| Last verified commit | 0f06eee8 |

## Goal

A test whose client port and server port run on different agents compiles to plans that the agents run: each client agent gets the server pool as a slice of count 0 (CON-41).

## Plan

- [ ] 1. Failing tests for each case and refusal
- [ ] 2. Implementation, golden files, checker
- [ ] 3. Controller.md, log entry, pull request

## Done and verified

Nothing yet.

## Remaining

All steps.

## Next action

Write the tests in `controller/internal/compiler/twoagents_test.go`.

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
