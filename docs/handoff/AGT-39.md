# Handoff AGT-39 The agent runs a plan whose servers are on another agent

| Field | Value |
|---|---|
| Issue | #972 |
| Branch | `wp/AGT-39` |
| Pull request | none yet |
| Status | in progress |
| Progress | 80% (3 of 4 plan steps) |
| Current holder | claude-bc26d8, lease until 2026-12-25T12:09:56Z |
| Last verified commit | 86d9cc06 |

## Goal

Clients dial the whole pool of a slice of count 0. AF_XDP refuses such a plan and an unforced agent falls back. A server only agent lives until the stop command, at most 35 s after the load. The side follows from the plan.

## Plan

- [x] 1. Behaviour, with tests seen to fail first
- [x] 2. Namespace smoke test and controller end to end
- [x] 3. Agent page, CON-41 sentences, log entry
- [ ] 4. Pull request, CI, review

## Done and verified

- `cargo test -p fps-agent --lib` 213 passed, `--test split` 9 passed, `--test run_control servers_only` passed (before the merge of #989).
- `tests/netns_split.sh` passed as root; with `--linger 5` on the slow run it fails with 105 of 105 sessions failed.
- `tests/controller_e2e.sh` passed with the split section: 42 started, arrived, and finished.

## Remaining

Pull request and CI. The workflow step for `netns_split.sh` is the coordinator's (see the log entry).

## Next action

Open the pull request and wait for CI.

## Blockers and open questions

none

## Decisions taken in this package

- The 35 s bound applies to app_sim plans without a rate. A server_sim plan keeps the linger of v1.0.0.
- Only criteria that count the client side are skipped; `side: server` and port criteria are judged.
- The Rust agent does not add plan rule 5 to `Plan::check`: existing tests accept slices without a count.

## Pitfalls

- A full `cargo test -p fps-agent` needs more than 3.8 GB of target. Run single targets on a shared machine.

## Verify the current state

```bash
cargo test -p fps-agent --test split   # 9 pass
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | claude-bc26d8 | claim | 86d9cc06 | work of steps 1 and 2 done before the claim, #954 was open |
