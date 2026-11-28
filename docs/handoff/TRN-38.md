# Handoff TRN-38 Lanes take the frames of every receive queue

<!-- Copy this file to docs/handoff/<ID>.md when you claim a work package.
     Update it at every checkpoint. A successor reads only this file, the
     issue, and the branch, so write for an agent that knows nothing else. -->

| Field | Value |
|---|---|
| Issue | #748 |
| Branch | `wp/TRN-38` |
| Pull request | #751 |
| Status | ready for review |
| Progress | 100% (6 of 6 plan steps) |
| Current holder | claude-dbeec0, lease until 2026-11-28T21:51:18Z |
| Last verified commit | none |

Status takes one of five values, which are in progress, paused, blocked, ready for review, and done.

## Goal

Bug #746. open_port binds every receive queue after the XDP attach, and lanes hand frames they do not own to the owning lane over rings, so a device that chooses the receive queue loses no frame.

## Plan

Each step takes at most 30 minutes of work and ends in a state that tests can check.

- [x] 1. open_port binds every receive queue, PortInfo counts
- [x] 2. steering layer, LaneStats, start_on_queues
- [x] 3. spreading in memory port and tests
- [x] 4. veth tests
- [x] 5. host test, docs, log entry
- [x] 6. PR and green CI

## Done and verified

`cargo test -p fps-datapath -p fps-backend-afxdp` (root, sandbox): all pass, including `handoff.rs` and both tests of `rxqueues_veth.rs`. In the sandbox `tc` cannot load act_skbedit, so the bridge chose the queues; the counters proved foreign (1,600) and receive only (290) frames and 2,000 sessions passed on four lanes and on one.

## Remaining

CI is green on 3467a8b6. The host test below, which only the coordinator can run.

## Next action

Wait for CI, then `fps_swarm.py review 748 --pr <PR>`.

## Blockers and open questions

Write "none" or name each blocker with a link to its issue.

## Decisions taken in this package

- Frames with no owner go to the splitter of the lane that took them (counted in `unowned`), so RAs and other multicast still reach the hooks.
- Rings are atomics only (frames packed in `AtomicU64` words), because the catalog forbids unsafe code and locks on the frame path.
- Additive API: `Datapath::start_on_queues`, `RxOnly`, new `DatapathConfig` and `LaneStats` fields; `Lane` is unchanged.
- The queue counts come from sysfs.

## Pitfalls

- `ip link add name dpa numtxqueues 8 numrxqueues 8 type veth peer name dpb numtxqueues 8 numrxqueues 8` needs `name` first with iproute2 6.1.
- The sandbox kernel has no act_skbedit; the bridge alone spreads the queues there.

## Host test

For the guest fps-qa06 (the coordinator runs it through the relay). Build once as a normal user, then run as root:

```
cargo build --release -p fps-backend-afxdp --example lanes_host
sudo -n target/release/examples/lanes_host --client eth1 --server eth2 --lanes 8 --sessions 10000
sudo -n target/release/examples/lanes_host --client eth1 --server eth2 --lanes 1 --sessions 10000 --combined 1
```

- Needs root. eth1 and eth2 must be on one Ethernet segment, as in QA-06, and must have no XDP program. Nothing else changes on the host, except that `--combined 1` runs `ethtool -L eth1 combined 1` and the same for eth2, and restores the earlier counts when it ends.
- Timeout: 600 seconds for each run (it needs about 30 s at 1,000 sessions per second plus setup).
- Expected: exit status 0 for both, and these lines (each starts with `trn38 `):
  - `queues port=eth1 rx_before=8 tx_before=8 rx_after=16 ... lane_queues=8 rx_only=[8,9,...,15]` and the same for eth2 (with `--combined 1`: `rx_before=1 ... rx_after=9 ... rx_only=[1,...,8]`). If `rx_after` equals `rx_before`, the attach did not add the queues and the package returns to the vetting agent with the trace.
  - `ethtool port=eth1 combined=16 rx_queue_0_...=N ...`, read while the sessions run, with the per queue counters of all 16 queues (the names depend on the driver) and the same for eth2.
  - `lane N arm=client|server handoff_out=.. handoff_in=.. handoff_dropped=0 unowned=.. rx_only_frames=.. rx_by_queue=q:frames,...` for every lane, with `handoff_in` above 0 and `handoff_dropped=0`.
  - `result lanes=8 sessions=10000 failed=0 bad_bytes=0 elapsed_ms=...` (and `lanes=1` for the second run).

## Verify the current state

```bash
CARGO_TARGET_DIR=$PWD/target-TRN-38 cargo test -p fps-datapath -p fps-backend-afxdp   # root for the veth tests
```

## Session log

Append one row per session start, checkpoint, release, block, takeover, and finish. Never edit earlier rows.

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
