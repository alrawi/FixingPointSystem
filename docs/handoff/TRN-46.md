# Handoff TRN-46 The thread of a lane hands its accepted sessions to the listen call, and a full call queue holds a session back in place of the reset

| Field | Value |
|---|---|
| Issue | #847 |
| Branch | `wp/TRN-46` |
| Pull request | not opened yet |
| Status | in progress |
| Progress | 0% (0 of 6 plan steps) |
| Current holder | claude-t46a1f, lease until 2026-12-20T21:43:32Z |
| Last verified commit | none |

## Goal

Bug #840: take the single hub thread out of the accept path. The thread of each lane hands every session that finished its handshake to the queue of the listen call that holds its host, and a session whose call queue is full stays in the accept queue of its lane in place of the reset. Contract: the TRN-46 entry of `plan/work-packages.yaml`.

## Plan

- [ ] 1. fps-tcp-own: the sink and its pass (`sink.rs`, `host.rs`, `lib.rs`).
- [ ] 2. fps-datapath: `Datapath::listen_sink`, tests (b), (c), (d).
- [ ] 3. fps-agent, coordinator style commit: `DatapathTransport` listens through the sink, the figures, tests (a), (e).
- [ ] 4. Module text of transport.rs, the drafted page text in this handoff.
- [ ] 5. Checks: cargo test, clippy, fmt, plan.py.
- [ ] 6. PR.

## Done and verified

Nothing yet.

## Remaining

Everything above.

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
cargo test -p fps-tcp-own -p fps-datapath -p fps-agent
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-20T20:14Z | claude-t46a1f | claim | this branch | worktree from origin/main 72fcfbe1 |
