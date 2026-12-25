# Handoff CON-41 A server slice of count 0 names a pool that other agents serve

| Field | Value |
|---|---|
| Issue | #969 |
| Branch | `wp/CON-41` |
| Pull request | none |
| Status | in progress |
| Progress | 66% (2 of 3 plan steps) |
| Current holder | claude-a3c7db |
| Last verified commit | 1328bde8 |

## Goal

Agent protocol 0.2.9 with no new field: a server `HostPoolSlice` of count 0 names a pool that other agents serve. The plan checker enforces it and allows a plan with servers only and no rates (#910).

## Plan

- [x] 1. Tests first, seen to fail, then the checker
- [x] 2. Contract text, version, examples, change entry
- [ ] 3. Pull request and CI

## Done and verified

Before any change: `pytest tools/contracts` gave 389 passed, 1 skipped, and `check_plans.py` passed the 1 example and the 13 golden plans.

After the change: the new tests were seen to fail (9 of them) before the checker, the text, and the examples existed. `pytest tools/contracts` gives 400 passed, 1 skipped. `validate.py` passes, and `check_plans.py` passes the 3 examples and the 13 golden plans. buf and Go are not installed here, so CI checks the proto format and the breaking rules.

## Remaining

The pull request and CI.

## Next action

Open the pull request.

## Blockers and open questions

The `engine_api_matches_the_proto_contract_version` test of `fps-agent` fails until `ENGINE_API` is 0.2.9 (AGT-39, outside these paths).

## Decisions taken in this package

- A slice of count 0 names in `port` a port of its own plan, the one through which the clients reach the hosts.
- A plan without a client pool slice needs a server slice with hosts, not only no rate.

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
