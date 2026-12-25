# Handoff CON-41 A server slice of count 0 names a pool that other agents serve

| Field | Value |
|---|---|
| Issue | #969 |
| Branch | `wp/CON-41` |
| Pull request | none |
| Status | in progress |
| Progress | 0% (0 of 3 plan steps) |
| Current holder | claude-a3c7db |
| Last verified commit | 1328bde8 |

## Goal

Agent protocol 0.2.9 with no new field: a server `HostPoolSlice` of count 0 names a pool that other agents serve. The plan checker enforces it and allows a plan with servers only and no rates (#910).

## Plan

- [ ] 1. Tests first, seen to fail, then the checker
- [ ] 2. Contract text, version, examples, change entry
- [ ] 3. Pull request and CI

## Done and verified

Before any change: `pytest tools/contracts` gave 389 passed, 1 skipped, and `check_plans.py` passed the 1 example and the 13 golden plans.

## Remaining

The three steps.

## Next action

Write the tests in `tools/contracts/test_plans.py`.

## Blockers and open questions

none

## Decisions taken in this package

none yet

## Pitfalls

`engine/fps-agent/tests/contract.rs` requires the proto header to name the version that the agent reports.

## Verify the current state

```bash
python3 -m pytest -q tools/contracts
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25T06:55Z | claude-a3c7db | claim | | |
