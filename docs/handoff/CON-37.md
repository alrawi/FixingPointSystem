# Handoff CON-37 The plan carries the place of the agent among the agents of its run

| Field | Value |
|---|---|
| Issue | #882 (with the agent part of bug #875) |
| Branch | `wp/CON-37` |
| Pull request | #885 |
| Status | ready for review |
| Progress | 100% (3 of 3 plan steps) |
| Current holder | claude-2dfdcf, lease until 2026-12-22T16:04:51Z |
| Last verified commit | 44cc269f (CI, 95 of 95 checks passed) |

## Goal

Add `Plan.agent_index` (agent protocol 0.2.8, field 19) and let the agent derive a seed of its own from it, so the agents of a run draw different streams. Index 0 or an absent field leaves every stream as it is. The approved design is in the comment of 2026-12-22 on bug #875.

## Plan

- [x] 1. Contract: proto field, versions, README rule 6, change entry, contract tests, wiki page.
- [x] 2. Agent: acceptance test 2 first (red), then `agent_seed()` and its readers.
- [x] 3. Handoff, log entry, CI, review.

## Done and verified

- Contract: `validate.py`, `check_plans.py`, `pytest tools/contracts` (389 passed, 1 skipped), `buf format`, `buf lint`, and `buf breaking` against `main` pass. `contracts/examples/` has no diff.
- Agent: with the field carried but not yet used, the schedule test and the fill test of `tests/agent_index.rs` failed (395 of 395 starts equal, 22 bodies shared); both pass with `agent_seed`.
- `cargo test -p fps-agent` passes except `afxdp_dhcp`, `afxdp_router`, and `afxdp_veth`, which the sandbox refuses (no permission to create the XSK map). `clippy` and `fmt` are clean.
- The coordinator renewed `controller/internal/agents/agentpb` in e8882d31.

## Remaining

none

## Next action

Review and merge pull request #885 (coordinator).

## Blockers and open questions

none

## Decisions taken in this package

none

## Pitfalls

none

## Verify the current state

```bash
python3 -m pytest -q tools/contracts
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-22 | claude-2dfdcf | claim | none | card on #882 |
| 2026-12-22 | claude-2dfdcf | checkpoint | 4eb20f36 | contract and agent part pushed |
| 2026-12-22 | claude-2dfdcf | finish | 44cc269f | CI green, ready for review |
