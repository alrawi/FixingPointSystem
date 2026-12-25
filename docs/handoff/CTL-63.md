# Handoff CTL-63 One run and one set of results for a test on two machines

| Field | Value |
|---|---|
| Issue | #971 |
| Branch | `wp/CTL-63` |
| Pull request | none yet |
| Status | in progress |
| Progress | 90% (5 of 6 plan steps) |
| Current holder | claude-96ca70, lease until 2026-12-25T09:40:00Z |
| Last verified commit | f73daae3 |

Status takes one of five values, which are in progress, paused, blocked, ready for review, and done.

## Goal

A test with the clients on one agent and the servers on another gives one run and one set of results (CTL-63, issue #971 and the five points of its comment, CON-42 for the REST properties).

## Plan

- [x] 1. Start and stop order, totals that count a session once
- [x] 2. Calibration over the mix of every plan
- [x] 3. CON-42 properties, HTML and CSV, planned backend fallback
- [x] 4. Captures on the agents that hold the port
- [x] 5. Clock limit setting, check of a test with agents that are too old
- [ ] 6. Wiki, pull request, CI

## Done and verified

Steps 1 to 5 with `cd controller && GOWORK=off GOPROXY=off go test ./internal/... ./cmd/...`. Every new test failed before its change.

## Remaining

Pull request and CI. Merge `origin/main` again once CON-42 is in it.

## Next action

Open the pull request and wait for CI.

## Blockers and open questions

none

## Decisions taken in this package

- A role comes from the plan. A plan that shows neither side counts as clients, so that no run waits for it.
- HTML and CSV name roles and arrivals only for a split run, so reports of v1.0.0 keep their bytes.
- `sideMetrics` in `multiagent/role.go` lists the prefixes of metrics with `side`, because `runs` cannot import `metrics`. A test compares it with the catalog.

## Pitfalls

- Plans of a hand written fake compiler need distinct `AgentIndex` values.
- `session.established` is written only when a session ends, so it cannot count arrivals.

## Verify the current state

```bash
cd controller && GOWORK=off GOPROXY=off go test ./internal/... ./cmd/...   # all ok
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-96ca70 | claim | f73daae3 | Code was written before the claim, which waited for #970 |
