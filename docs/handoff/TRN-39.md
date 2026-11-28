# Handoff TRN-39 No frame is lost between the lanes under bulk load

| Field | Value |
|---|---|
| Issue | #755 |
| Branch | `wp/TRN-39` |
| Pull request | not opened yet |
| Status | paused (waits for the guest measurement) |
| Progress | 30% (1 of 4 plan steps) |
| Current holder | see the status card on #755 |
| Last verified commit | see the session log |

## Goal

The first full QA-06 run lost 1,300 to 4,200 frames per lane at the handoff rings under bulk load. Make the loss visible (ring high water, kernel socket counters), measure which rings fill and whether the owning lane was running, choose the remedy from that measurement, and document the burst that the handoff absorbs.

## Plan

- [x] 1. Instrumentation: kernel counters of every socket in `HandoffCounters`, ring high water, drops per owner lane, owner idle age at a drop, and a bulk mode with per thread scheduling in `lanes_host`.
- [ ] 2. The guest measurement (owner only, see Host test). Choose the remedy from it.
- [ ] 3. The remedy, the no root test on `spread_pair` (four lanes, eight receive queues per side, one lane stalls a few milliseconds), the memory at 8 and 16 lanes.
- [ ] 4. The Transport page (lanes section and limits table), log entry, PR, CI.

## Done and verified

Step 1: `cargo test -p fps-datapath --lib steer` (3 tests pass), `cargo clippy -p fps-datapath -p fps-backend-afxdp --all-targets` clean, `cargo build -p fps-backend-afxdp --examples`.

## Remaining

Steps 2 to 4.

## Next action

Run the Host test below on fps-qa06 and give the `ring`, `kernel`, and `sched` lines to the worker.

## Blockers and open questions

The remedy depends on the measurement (see Decisions).

## Decisions taken in this package

- `FrameIo::kernel_counters` is a default method (returns `None`), so no other implementor changes. `AfXdpQueue` reads `XDP_STATISTICS`.
- The lane thread publishes the kernel counters to atomics every 20 ms and once more when its `Steered` queue drops (at stop), because the socket belongs to the lane thread and `getsockopt` needs the queue.
- "Owner was running" is measured two ways: `dropped_owner_idle` counts drops at a moment when the owner had not begun a receive pass for 1 ms or more (descheduled, or busy elsewhere), and the example prints `/proc` schedstat run and wait time of every thread. A drop with a small owner age means the owner polled and was slower than the producers, which a pin or a bigger ring would not fix as well as a second consumer.

## Pitfalls

None yet.

## Host test

Two ways, both as root on fps-qa06, both as plain argv.

1. The setup that showed the drops (agent workers on every lane, now with the lane counters in the agent log):
```
bench/qa06/run.sh OUT --agent target/release/fps-agent --backends af_xdp --benchmarks throughput
```
The lane line of `fps-agent.log` now ends with `ring_high_water N dropped_owner_idle N drop_owner_age_max_us N kernel_rx_dropped N kernel_rx_ring_full N kernel_rx_fill_empty N` (maxima and sums over both arms of a lane; the parser reads them as lane stats with no change).

2. The example, with the sessions now spread over every lane (one lane in a round robin per session, every host of that lane) and a multi thread runtime:
```
cargo build --release -p fps-backend-afxdp --example lanes_host
sudo target/release/examples/lanes_host --client eth1 --server eth2 --lanes 8 --sessions 512 --bulk-mb 32 --streams 64
```
Timeout 600 s. It changes nothing on the host. The `ring`, `kernel`, and `sched` lines give the per ring evidence. Expected today: `failed=0 bad_bytes=0`, and every lane with `handoff_out` far above 0.

After the remedy both must show `handoff_dropped` 0 and kernel counters 0.

## Verify the current state

```bash
cargo test -p fps-datapath --lib steer
cargo build -p fps-backend-afxdp --examples
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-11-28T23:5x | claude-341aaa | claim | | claimed #755 |
| 2026-11-28T24:0x | claude-341aaa | checkpoint | | instrumentation, waits for the measurement |
