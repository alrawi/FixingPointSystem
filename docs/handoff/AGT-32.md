# Handoff AGT-32 The agent shows which thread falls behind and takes the lane and stack settings as flags

| Field | Value |
|---|---|
| Issue | #786 |
| Branch | `wp/AGT-32` |
| Pull request | none yet |
| Status | in progress |
| Progress | 0% (0 of 5 plan steps) |
| Current holder | claude-a32c01, lease until 2026-11-30T16:57:45Z |
| Last verified commit | none |

Status takes one of five values, which are in progress, paused, blocked, ready for review, and done.

## Goal

Add the figures that name the thread that falls behind in a forced AF_XDP run (stack second line every second, passes, thread times of the hub and the workers, hub counters with lag and busy time) and the flags for the lane and stack settings, with today's values as defaults. No default and no behavior changes.

## Plan

- [ ] 1. Stack second line every second, with passes.
- [ ] 2. Thread times of the hub and the workers from /proc/self/task.
- [ ] 3. Hub counters, lag, and busy time in transport.rs.
- [ ] 4. Flags and the settings line, with the equality test.
- [ ] 5. Handoff (Host test, Shared page notes), Agent page, log entry, checks, PR.

## Done and verified

Nothing yet.

## Remaining

Everything.

## Next action

Step 1.

## Blockers and open questions

none

## Decisions taken in this package

none yet

## Pitfalls

none yet

## Verify the current state

```bash
cargo test -p fps-agent
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-11-30T15:28Z | claude-a32c01 | claim | none | claimed #786 |
