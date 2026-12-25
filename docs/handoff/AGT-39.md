# Handoff AGT-39 The agent runs a plan whose servers are on another agent

| Field | Value |
|---|---|
| Issue | #972 |
| Branch | `wp/AGT-39` |
| Pull request | #990 |
| Status | ready for review |
| Progress | 100% (4 of 4 plan steps) |
| Current holder | claude-bc26d8, lease until 2026-12-25T12:09:56Z |
| Last verified commit | 4f5e0b94 |

## Goal

Clients dial the whole pool of a slice of count 0. AF_XDP refuses such a plan and an unforced agent falls back. A server only agent lives until the stop command, at most 35 s after the load. The side follows from the plan.

## Plan

- [x] 1. Behaviour, with tests seen to fail first
- [x] 2. Namespace smoke test and controller end to end
- [x] 3. Agent page, CON-41 sentences, log entry
- [x] 4. Pull request, CI, review

## Done and verified

- After the merge of #991: `cargo test -p fps-agent --lib` 214 passed, `--test split` 10 passed, `--test run_control` 6 passed and 1 ignored, fmt and clippy clean on those targets.
- `tests/netns_split.sh` passed as root with three runs. Negative controls: `--linger 5` on the slow run fails 105 of 105 sessions, and with `serves_remote` switched off the run in both directions fails all 63 slow sessions.
- `tests/controller_e2e.sh` passed with the split section: 42 started, arrived, and finished (before the rule for both directions).

## Remaining

Review and merge of #990. CI passed on 4f5e0b94 with 82 of 82 checks.

## Next action

The coordinator reviews and merges #990.

## Blockers and open questions

none

## Decisions taken in this package

- An agent of both directions stays until its servers are quiet for the linger time, at most 35 s after the load.
- The 35 s bound applies to app_sim plans without a rate. A server_sim plan keeps the linger of v1.0.0.
- Only criteria that count the client side are skipped; `side: server` and port criteria are judged.
- The Rust agent does not add plan rule 5 to `Plan::check`: existing tests accept slices without a count.

## Pitfalls

- A full `cargo test -p fps-agent` needs more than 3.8 GB of target. Run single targets on a shared machine.

## Verify the current state

```bash
cargo test -p fps-agent --test split   # 10 pass
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-bc26d8 | claim | 86d9cc06 | work of steps 1 and 2 done before the claim, #954 was open |
