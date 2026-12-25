# Handoff AGT-40 The agent says which address or route is missing before a run

| Field | Value |
|---|---|
| Issue | #973 |
| Branch | `wp/AGT-40` |
| Pull request | none yet |
| Status | in progress |
| Progress | 0% (0 of 4 plan steps) |
| Current holder | see the lease on the card |
| Last verified commit | 7f85c574 |

## Goal

On the kernel backend, prepare (and `fps-agent run`) says which local address or route to a pool on another agent is missing, with the command that repairs it, and changes nothing on the host.

## Plan

- [ ] 1. `src/hostcheck.rs` with unit tests, seen to fail first
- [ ] 2. Netlink lookups, wired into the session and the standalone run
- [ ] 3. `tests/netns_check.sh` as root, CI step, Agent page, log entry
- [ ] 4. Pull request, CI, review

## Done and verified

Nothing yet.

## Remaining

All steps.

## Next action

Write the unit tests of `hostcheck`.

## Blockers and open questions

none

## Decisions taken in this package

none yet

## Pitfalls

- The sandbox kernel has no IPv6.

## Verify the current state

```bash
cargo test -p fps-agent --lib hostcheck
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-25 | AGT-39 worker | claim | 7f85c574 | |
