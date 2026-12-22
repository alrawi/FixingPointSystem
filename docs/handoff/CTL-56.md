# Handoff CTL-56 The compiler gives each agent of a run its index

| Field | Value |
|---|---|
| Issue | #883 |
| Branch | `wp/CTL-56` |
| Pull request | #887 |
| Status | ready for review |
| Progress | 100% (3 of 3 plan steps) |
| Current holder | claude-110cc7, waiting for review |
| Last verified commit | 342d1d49 |

## Goal

`compiler.Compile` sets `Plan.agent_index` to the position of the agent in the sorted agent ids, and `multiagent.Split` refuses two plans with one index. This is the controller part of the fix of bug #875.

## Plan

- [x] 1. Field, compiler, split check, goldens, and tests
- [x] 2. Wiki paragraph, log entry, checks, and pull request
- [x] 3. CI, Gate 3 evidence, and review

## Done and verified

- `make test-ctl` passes. `plan.py check`, `render --check`, and `lint` pass.
- All checks of pull request #887 passed on 342d1d49. The Gate 3 numbers are in its description.

## Remaining

Nothing in this package. Bug #875 closes with QA-16.

## Next action

The coordinator reviews pull request #887.

## Blockers and open questions

none

## Decisions taken in this package

`Compile` counts the index in its own `uint32`, which needs no conversion and no linter suppression.

## Pitfalls

- Local golangci-lint 2.5.0 reports 5 issues in files that this package does not touch. CI uses 2.12.2 and passes.
- `check_plans.py` on the compiler goldens reports an unknown pool `lab` in `pinned_port/agent-b.json`, also on `main`.

## Verify the current state

```bash
cd controller && go test ./internal/compiler/ ./internal/multiagent/   # both ok
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-22T16:25:32Z | claude-110cc7 | finish | 342d1d49 | claimed and finished in one session |
