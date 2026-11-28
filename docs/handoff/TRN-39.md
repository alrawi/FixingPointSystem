# Handoff TRN-39 No frame is lost between the lanes under bulk load

| Field | Value |
|---|---|
| Issue | #755 |
| Branch | `wp/TRN-39` |
| Pull request | not opened yet |
| Status | in progress (CI, then the guest runs) |
| Progress | 85% (3 of 4 plan steps) |
| Current holder | see the status card on #755 |
| Last verified commit | see the session log |

## Goal

The first full QA-06 run lost 1,300 to 4,200 frames per lane at the handoff rings under bulk load. Make the loss visible (ring high water, kernel socket counters), measure which rings fill and whether the owning lane was running, choose the remedy from that measurement, and document the burst that the handoff absorbs.

## Plan

- [x] 1. Instrumentation: kernel counters of every socket in `HandoffCounters`, ring high water, drops per owner lane, owner idle age at a drop, and a bulk mode with per thread scheduling in `lanes_host`.
- [x] 2. The guest measurement (coordinator, 2026-11-29, qa06 throughput at cfb2066a). Remedy chosen.
- [x] 3. The remedy (one ring per lane and arm for all producers, 4,096 frames), the no root test `engine/fps-datapath/tests/handoff_bulk.rs`, the memory at 8 and 16 lanes.
- [x] 4. The Transport page (lanes section and limits table), log entry.
- [ ] 5. PR, CI, then the guest acceptance runs (Host test).

## Done and verified

- `cargo test -p fps-datapath --lib steer` (4 tests, one new for several producers), `--test handoff` (3), `--test handoff_bulk` (2, run four times, stable). Clippy clean on fps-datapath, fps-backend-afxdp, fps-agent.
- The no root test fails before the change: with the pair rings of 256 frames `a_stall_within_the_burst_loses_no_frame` dropped `[47, 64, 0, 18]` frames on lanes 0 to 3 (ring high water 256, drops while the owner was away 2 to 4 ms). After the change every lane drops 0 (high water at most 552 of 4,096).
- Guest evidence at cfb2066a (coordinator): qa06 throughput, kernel counters 0 on every lane and level; drops only at the handoff rings, high water 256 at 64 and 256 flows, 10 to 30% of the drops while the owner was away 1 to 4 ms.

## Remaining

The guest acceptance runs (three times each, 8 workers and 1 worker) and the other ladders; see Host test.

## Next action

Coordinator runs the Host test at the PR head and reads `handoff_dropped`, `ring_high_water`, and the kernel counters of every lane.

## Blockers and open questions

The remedy depends on the measurement (see Decisions).

## Decisions taken in this package

- `FrameIo::kernel_counters` is a default method (returns `None`); `AfXdpQueue` reads `XDP_STATISTICS`. The lane thread publishes the counters every 20 ms and when it stops, because the socket belongs to the lane thread.
- Remedy: one ring per lane and arm that all other lanes produce into (a bounded queue with a sequence number per slot, atomics only), 4,096 frames by default, in place of one ring of 256 per ordered pair. Why: the guest shows both causes (owner slow in bursts, owner away 1 to 4 ms), and lanes 5 to 7 filled while lanes 0 to 4 had room at 16 flows, so a shared ring uses the room that others leave. Memory `2 * lanes * ring * slot` with 1,700 byte slots: 115 MB at 8 lanes, 230 MB at 16 (4,096 per pair: 0.8 GB and 3.5 GB). Not chosen: pinning (16 busy threads on 8 vCPUs, so the wait only moves), slots sized by the frame (saves memory, not loss; a later step if the 230 MB matters).
- The burst absorbed is 4,096 frames (about 6 MB) per lane and arm, about 27 ms at 150,000 frames per second into a lane. Beyond it frames drop and are counted.
- `ring_high_water` is now the high water of the lane's own ring, `[(lane, n)]`.

## Pitfalls

- `lanes_host` bulk mode loads all lanes but the guest device delivered every frame to the queue of the lane that sends, so it hardly uses the handoff (coordinator, 2026-11-29). A client host reaches only server hosts of its own lane, so the example cannot force cross lane traffic. Use the qa06 run for the handoff.
- In `handoff_bulk.rs` a client of one lane that connects to a server host of another lane fails (the lane limit), so each session uses hosts of one lane.

## Host test

All as root on fps-qa06, plain argv, nothing changed on the host. Build the agent from the PR head first.

1. Throughput ladder, AF_XDP forced, 8 workers, three times (change `OUT` each time):
```
bench/qa06/run.sh OUT --agent target/release/fps-agent --backends af_xdp --benchmarks throughput
```
2. The same with one worker: the same argv plus `--workers 1`.
3. The other ladders (session rate, concurrency, TLS): the same argv with `--benchmarks session_rate,concurrency,tls` (qa06.py takes a comma list).

Timeout: as for the QA-06 runs of 2026-11-28. Expected: every lane line of `fps-agent.log` has `handoff_dropped 0`, `kernel_rx_dropped 0 kernel_rx_ring_full 0 kernel_rx_fill_empty 0`, `ring_high_water` far below 4096, and throughput within 10% of the QA-06 result of 2026-11-28 (17.4, 20.7, 19.6 Gbit/s at 16, 64, 256 flows in the measurement run). If a lane drops, read `dropped_owner_idle` and `drop_owner_age_max_us` and return the numbers.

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
| 2026-11-29T00:5x | claude-341aaa | checkpoint | | measurement read, remedy built, test, Transport page |
