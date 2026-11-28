# Handoff AGT-31 The agent opens every receive queue of its ports

| Field | Value |
|---|---|
| Issue | #749 |
| Branch | `wp/AGT-31` |
| Pull request | #752 |
| Status | ready for review |
| Progress | 100% (5 of 5 plan steps) |
| Current holder | claude-a31e7c, lease until 2026-11-28T22:44:20Z |
| Last verified commit | 482e86fb |

Status takes one of five values, which are in progress, paused, blocked, ready for review, and done.

## Goal

Bug #746. Move `start_af_xdp` onto the ports and the steering of TRN-38: every receive queue of each port has a socket, the lanes keep following the workers and the transmit queues, and the other receive queues go to the datapath as receive only queues.

## Plan

- [x] 1. `start_af_xdp` hands the receive only queues to `Datapath::start_on_queues`; `start_on_queues_with`
- [x] 2. Port line and lane summary
- [x] 3. In memory test on `spread_pair`, veth test with the TRN-38 layout
- [x] 4. Docs (Agent.md), log entry, host test
- [x] 5. PR and green CI

## Done and verified

- `cargo test -p fps-agent --lib backend` (root, sandbox): 34 pass, including `four_lanes_on_ports_with_more_receive_queues_complete_every_session` (64 sessions, handoff_in and rx_only_frames above 0, handoff_dropped 0).
- `cargo test -p fps-agent --test afxdp_veth` (root, sandbox): 4 pass, including the new bridged test: 4 lanes, `rx_only 4:copy,5:copy,6:copy,7:copy` on both ports, 174 of 174 sessions on both sides, handoff_in and handoff_out above 0 on every lane, `handoff_dropped 0`. In the sandbox the bridge chose the queues (no `act_skbedit` check was needed to see foreign frames).
- `cargo clippy -p fps-agent --all-targets -- -D warnings`: clean.

## Remaining

CI is green on 482e86fb (afxdp, rust, agent). The host test below, which only the coordinator can run.

## Next action

Run the host test and post the result on PR #752; bug #746 closes after it.

## Blockers and open questions

none

## Decisions taken in this package

- The lane limit is unchanged: the smaller of the rx and tx queue counts of each port, read from sysfs before the attach, so the lanes follow the workers and the transmit queues.
- Additive API: `backend::start_on_queues_with(plan, sides, queues, RxOnly)`; `start_on_queues` calls it with none. `BoundPort` gained `lane_queues` and `rx_only`.
- Log form: the port line keeps `... queues <modes> xdp_driver_mode <M>` (bench/qa06 parses that) and appends `lane_queues 0,1,.. rx_only Q:mode,..` (`rx_only none` when empty). The lane line appends `handoff_out`, `handoff_in`, `handoff_dropped`, `unowned`, `rx_only_frames` as `key value` pairs, summed over both arms. `rx_by_queue` is not printed in this form.
- `xdp_driver_mode` is still decided by the lane queues alone.

## Pitfalls

- A veth test in a namespace needs `ip netns exec` for the helper; the bridged layout makes a second namespace `<name>b` that `Drop` removes.

## Host test

For the guest fps-qa06 (the coordinator runs it through the relay). Build once as a normal user in the checkout, then run as root (the script calls `sudo -n` itself):

```
cargo build --release -p fps-agent
bench/qa06/run.sh /tmp/agt31-w8 --agent target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=1000 --client-if eth1 --server-if eth2
bench/qa06/run.sh /tmp/agt31-w1 --agent target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=1000 --client-if eth1 --server-if eth2 --workers 1
```

- The first run has one worker per vCPU (the default, 8 on fps-qa06); the second has one worker. Check `bench/qa06/qa06.py --help` if an option name differs on the checkout; the intent is `session_rate` at 1,000 sessions per second, AF_XDP forced, nothing else.
- Needs root (sudo -n). Changes only eth1 and eth2 for the length of the run (they move into two namespaces and back).
- Timeout: 900 seconds each.
- Expected: exit status 0, at most 0.1% failed sessions in each run (`failed_ratio` below 0.001 in the report), and in the agent log of each run the port lines with `lane_queues 0,..` and `rx_only` listing the queues after the lanes (for example 8 lanes: `rx_only 8:...,15:...`), and lane lines with `handoff_in` above 0 and `handoff_dropped 0`. With one worker: one lane, and `rx_only` lists the other queues. If the failures stay near 90% with one worker, bug 746 has a second cause: send the agent log and the lane lines to the vetting agent.

## Verify the current state

```bash
CARGO_TARGET_DIR=$PWD/target-AGT-31 cargo test -p fps-agent --lib backend   # no root
CARGO_TARGET_DIR=$PWD/target-AGT-31 cargo test -p fps-agent --test afxdp_veth   # root
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-11-28T21:25Z | claude-a31e7c | claim | none | claimed #749 |
| 2026-11-28T21:50Z | claude-a31e7c | ready for review | 482e86fb | PR #752, CI green |
