# Handoff TRN-19 AF_XDP frame rate on a KVM guest

| Field | Value |
|---|---|
| Issue | #573 |
| Branch | `wp/TRN-19` |
| Pull request | not yet |
| Status | in progress |
| Progress | 0% (0 of 4 plan steps) |
| Current holder | claude-t19a7c, see the status card on #573 |
| Last verified commit | none |

## Goal

A host test for the frame layer alone (no TCP stack): frames of 64 and 1,500 bytes from `eth1` to `eth2` of the guest fps-qa06 through `fps-backend-afxdp`, one and four transmit queues, a socket on every receive queue after the attach, rings of 2,048 and 4,096, busy polling against the datapath idle sleep. Every frame sent is received or in a named drop counter. The coordinator runs it and commits the results.

## Plan

- [ ] 1. Claim commit, handoff.
- [ ] 2. The example `frame_rate` with its logic generic over `FrameIo`, unit tests on `memory::spread_pair`.
- [ ] 3. Run on a veth pair here if root allows, fix, clippy, fmt.
- [ ] 4. Transport page, log entry, PR, CI, Host test section.

## Done and verified

nothing yet

## Remaining

everything above

## Next action

Write `engine/fps-backend-afxdp/examples/frame_rate.rs`.

## Blockers and open questions

none

## Decisions taken in this package

none yet

## Pitfalls

none yet

## Host test

to be written

## Verify the current state

```bash
cargo build -p fps-backend-afxdp --examples
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-11-29T05:3x | claude-t19a7c | claim | | claimed #573 |
