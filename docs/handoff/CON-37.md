# Handoff CON-37 The plan carries the place of the agent among the agents of its run

| Field | Value |
|---|---|
| Issue | #882 (with the agent part of bug #875) |
| Branch | `wp/CON-37` |
| Pull request | not open yet |
| Status | in progress |
| Progress | 0% (0 of 3 plan steps) |
| Current holder | claude-2dfdcf, lease until 2026-12-22T16:04:51Z |
| Last verified commit | none |

## Goal

Add `Plan.agent_index` (agent protocol 0.2.8, field 19) and let the agent derive a seed of its own from it, so the agents of a run draw different streams. Index 0 or an absent field leaves every stream as it is. The approved design is in the comment of 2026-12-22 on bug #875.

## Plan

- [ ] 1. Contract: proto field, versions, README rule 6, change entry, contract tests, wiki page.
- [ ] 2. Agent: acceptance test 2 first (red), then `agent_seed()` and its readers.
- [ ] 3. Handoff, log entry, CI, review.

## Done and verified

Nothing yet.

## Remaining

All steps.

## Next action

Write the contract commit of step 1.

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
