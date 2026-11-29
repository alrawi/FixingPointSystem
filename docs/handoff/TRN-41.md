# Handoff TRN-41 The AF_XDP session rate holds for 120 s and closes on the kernel backend

| Field | Value |
|---|---|
| Issue | #774 |
| Branch | `wp/TRN-41` |
| Pull request | see the PR of the branch |
| Status | in progress (round 1: timeline, counters, test, host commands) |
| Progress | 35% (round 1 of the package) |
| Current holder | claude-t41a7c |
| Last verified commit | see the session log |

## Goal

The forced AF_XDP backend passed 90,000 sessions per second for 10 s on fps-qa06 and completed 33,019 per second over 120 s with 63% failed. Say at which second the rate falls and which counter moves first, find the cause, remove it, then remove our part of the distance to the kernel backend. A cause in `engine/fps-agent/` stops at the trace: an AGT package carries that change.

## Plan

- [x] 1. The first timeline, from the committed files of the run of 2026-11-29 (`engine/fps-datapath/results/trn41/`).
- [x] 2. The missing counters in `HostCounters`, `OwnStats`, `LaneStats`, `Monitor`.
- [x] 3. The test without root on `fps_backend_afxdp::memory` ports.
- [x] 4. Host test commands (below).
- [ ] 5. The guest run of the counters (coordinator), the cause, the change, each change measured alone.
- [ ] 6. Profile, 120 s x3, 600 s, throughput/concurrency/TLS rows, both backends on one commit, limits table.

## The first timeline (read from the files, no new run)

Source: `bench/qa06/results/2026-11-29-fps-qa06/steady120/af_xdp/session_rate-90000.steady120.both.jsonl.gz` (126 snapshots, one per second), the kernel hold `steady120/kernel/session_rate-100000.steady120.{client,server}.jsonl.gz`, `logs/`, and the README "Reading of record". `engine/fps-datapath/results/trn41/timeline.py` reads them and writes `af_xdp.csv` and `kernel.csv` (per second: attempted, established, completed, failures by reason, live sessions per side, bytes). Each row is the change of the cumulative counters between two snapshots. A snapshot lands at a batch boundary, so single seconds of 78k or 101k for 90k offered are artifacts of the snapshots (the kernel hold has 37 such seconds, all single, around a mean of 99.8k).

Offered 90,000 per second, so the bar is 81,000 completed. The load plan has a 3 s ramp, then the steady phase from snapshot 3 (07:21:37) to snapshot 122.

| Snapshot (UTC) | Completed | Observation |
|---|---|---|
| 4 to 9 (07:21:38 to :43) | 87.7k to 90.4k | Normal: client live 56 to 166, server live 25 to 72. |
| 10 (07:21:44) | 82,546 (91.7%) | First sign. Server accepted 81,755 (against 90.1k), client live 166 to 7,801, server live 35 to 1,150, bytes rx 5.77 to 5.28 MB. No failure yet. |
| **11 (07:21:45)** | **57,913 (64%)** | **First second below 90% of the offered rate**, the 9th second of the steady phase. Client live 40,204. |
| 12 (07:21:46) | 46,648 | First failures: `unexpected_reset` 508 (client). |
| 16 (07:21:50) | 40,011 | First `connect_timeout` 2,926, five seconds after the first stall as the 5 s connect timeout predicts. |
| 17 (07:21:51) | 22,863 | First `expect_timeout` 5,551. |
| 24 (07:21:58) | 14,572 | Client live peaks at 392,580; server live stays at 0 to 18k. |
| 34 (07:22:08) | 12,105 | First `internal` failures (90,540), which are the memory guard refusing starts (see below). |
| 58 (07:22:32) | 95,751 | Recovery: 90k completed again for 17 s (snapshots 58 to 75). |
| **76 (07:22:50)** | **76,449** | **The second fall**, 18 s after the recovery (snapshots 58 to 75 ran clean). Snapshots 77 to 80 repeat the first pattern. |
| 81 to 125 (07:22:55 to 07:23:39) | 0 | The end state, 45 s: no completed session. Client attempts 90k per second, of which about 86.6k fail `internal`, and about 3.3k per second establish and then get `unexpected_reset` (established equals reset every second). Server attempted 0. Client live about 1,800. |

Findings, each in the files:

1. **The second at which completed first falls below 90% of offered is snapshot 11 (07:21:45), the ninth second of the steady phase.** Snapshot 10 is the first counter movement (accepted, live sessions, bytes); a single second at 82,546 is above the bar.
2. **The counter that moves first is on the server side:** `sessions.attempted` of the server (accepted sessions) falls to 81,755 and the live sessions of both sides rise, with no failure reason yet. Failures follow in this order: `unexpected_reset` (two seconds later), `connect_timeout` (five seconds later), `expect_timeout`, then `internal`.
3. **Established on the client side stays above accepted on the server side.** At 07:22:08 the client established 64,705 sessions and the server accepted 0 in that snapshot (546 at :09, 12,003 at :08). The stack completed handshakes that the application side did not take, so the break is in or after the accept queue of the stack, not in the handshake of the lanes. Server accepts of 0 for whole seconds (07:22:08, :09, :19, :22, :30, :55 on) match a full accept path.
4. **It is not a cliff after a fixed horizon but two falls and a stuck end state.** The first starts 9 s after the start of load, the second 18 s after recovery. It recovers by itself after 47 s (07:22:32), when the client live sessions have drained.
5. **The end state is the memory guard.** The agent log reports `refused 5,741,691 ... memory pressure 5,741,691, of them accepts 1,025,952`, `peak live 413,673`, `least available 864 MiB`. The pressure brake refuses when available memory is below `max(available/16, 256 MiB)`, about 905 MiB here. In the last 45 s only about 1,800 session sides were live, yet every accept was refused for pressure, so 13 GiB or so stayed in use without live sessions to explain it. The 15 s run at 94,868 shows what a live side costs: peak live 410,071, least available 6,126 MiB of 14,906 MiB, about 22 KiB a side (the guard assumes 18 KiB). Peak live 413,673 in the 120 s run is about 9 GiB at that cost, so about 4 GiB or more of the 13 GiB was not live sessions. That memory is held by something that outlives the sessions: the allocator, or capacity that the stack never gives back (slots, table, heaps). **This is what makes the failure permanent, and it is a candidate second cause, separate from the cause of the first fall.**
6. **Kernel arm for comparison** (`kernel.csv`): 120 s at 100k, 12,252,316 sessions, 0 failed, client live peak 2,430, least available 15,049 MiB, no seconds in a row below the bar.
7. **The concurrency level 336,359 that failed (13.7%)** is not read from a timeline (no per second file is committed for it). Its log shows 53,067 failed of 389,426, peak live 672,718, no guard refusal, least available 4,581 MiB, and a 3 s ramp that asks for about 112,000 connects per second. That is above the 90,000 that this backend passed, and the first fall of the 90k run came with the same signs (live sessions piling up on the client, accepts slower than connects), so the likeliest reading is the same overload and not a separate cause. Not verified: it needs the per second file of that level, which a run of the counters below gives.

### What the timeline lacks

The snapshot has only the session counters (attempted, established, succeeded, failed by reason, concurrent) and bytes. It lacks every item that the issue asks for beyond them:

- the connections of the stack by state on each side, the length of the timer heap and of the connection table, and the slots of the store;
- SYN and SYN-ACK retransmissions, SYNs dropped at a full backlog, resets sent by the stack, the accept queue and the backlog pending;
- the queue depth and the resets of the hub (`engine/fps-agent/src/transport.rs`, outside TRN);
- the handoff counters and the ring high water mark per second (only the end of the run has them);
- the kernel counters of every socket per second (only the end of the run has them, and they are all 0 there);
- the CPU time and the run queue wait of each lane thread, worker thread, and the hub thread;
- the contention on the lock of the stack, which the lane thread, the session tasks, and the hub share;
- the guard figures per second: live sides, refusals, the available memory, and the resident size of the process.

## Counters added in round 1 (all inside the TRN paths)

- `fps_tcp_own::host::HostCounters`: `syn_retransmits`, `synack_retransmits`, `syn_dropped_backlog`, `port_wraps`, `port_conflicts`, `port_exhausted`, `time_wait_reused`, `timers_stale`, `holds_expired`.
- `fps_tcp_own::HostSizes` (cheap) and `HostState` (counts by state, one pass over the slots): live, table, slots, free, timer heap, pacing heap, backlog pending, accept queued, accept waiters, dirty, out queue, next port. `OwnStats` carries `client_sizes`, `server_sizes`, and the lock counters `lock_contended`, `lock_wait_ns`, `lock_wait_max_ns`; `OwnStack::state()` gives `OwnState` with the counts by state.
- `fps_datapath::LaneStats`: `lane_loop` (`LoopStats`: busy passes, sleeps, longest pass in microseconds, slow passes above 1 ms, and the lane thread CPU time and run queue wait from `/proc/thread-self/schedstat`), `client_host` and `server_host` (`HostCounters`).
- `fps_datapath::Monitor::states()` and `Datapath::states()`: the counts by state per lane. It holds the lock of each stack for one pass over its slots, so read it once a second and not from the memory guard probe.
- `fps_datapath::thread_times()`: the same scheduler times of the calling thread, for the agent to read for its worker and hub threads.

### Shared page notes: the exact diff for the agent log (do not edit in this PR; the coordinator applies it)

This diff compiled against the branch (`cargo check -p fps-agent`) and was reverted. It adds one line per lane at the end of the run. A per second timeline needs a second change that this package cannot make or test: a sampling call in the loop of `engine/fps-agent/src/run.rs` around `printer.line(...)` that calls `Monitor::stats()` once a second and `Monitor::states()` once a second (not more) and writes a `stack` JSON line next to the snapshot, with the hub's queue depth and resets and `fps_datapath::thread_times()` for the hub and worker threads. `Active` needs to hand out the `Monitor` (`backend.datapath().monitor()`).

```diff
--- a/engine/fps-agent/src/run.rs
+++ b/engine/fps-agent/src/run.rs
@@ -987,6 +987,38 @@ pub fn run(
             kernel_sum(s, |k| k.rx_fill_ring_empty_descs),
             if lane.panicked { " panicked" } else { "" }
         )?;
+        // TRN-41: what the lane thread and the two hosts of its stack did.
+        let (l, c, v) = (&s.lane_loop, &s.client_host, &s.server_host);
+        writeln!(
+            log,
+            "fps-agent: stack lane {n} busy_passes {} sleeps {} pass_max_us {} slow_passes {} \
+             thread_cpu_ns {} thread_runq_wait_ns {} syn_retransmits {} synack_retransmits {} \
+             syn_dropped_backlog {} resets_sent {} aborted {} retransmits {} port_wraps {} \
+             port_conflicts {} port_exhausted {} time_wait_reused {} timers_stale {} holds_expired {} \
+             client_timer_heap {} client_table {} server_timer_heap {} server_table {} \
+             lock_contended {} lock_wait_ns {} lock_wait_max_ns {}",
+            l.busy_passes,
+            l.sleeps,
+            l.pass_max_us,
+            l.slow_passes,
+            l.thread.cpu_ns,
+            l.thread.runq_wait_ns,
+            c.syn_retransmits,
+            v.synack_retransmits,
+            v.syn_dropped_backlog,
+            c.resets_sent + v.resets_sent,
+            c.aborted + v.aborted,
+            c.retransmits + v.retransmits,
+            c.port_wraps,
+            c.port_conflicts,
+            c.port_exhausted,
+            v.time_wait_reused,
+            c.timers_stale + v.timers_stale,
+            c.holds_expired + v.holds_expired,
+            s.stack.client_sizes.timer_heap,
+            s.stack.client_sizes.table,
+            s.stack.server_sizes.timer_heap,
+            s.stack.server_sizes.table,
+            s.stack.lock_contended,
+            s.stack.lock_wait_ns,
+            s.stack.lock_wait_max_ns,
+        )?;
     }
     // A session that the guard refused is a failed session whatever the
     // criteria say, because the server side does not count it.
```

(The lock fields were added after the compile check; they are plain `u64` fields of `OwnStats`, which `s.stack` is.)

## The cause: what is known, and what is not

**Not found yet.** The own stack alone does not reproduce the fall, and the places of the issue that sit inside the TRN paths are ruled out by measurement here (no root, `fps_backend_afxdp::memory` ports):

| Place of the issue | Measurement | Result |
|---|---|---|
| Connection table, timer heap, FIN-WAIT-2 and TIME-WAIT state that grows | `tests/steady_rate.rs` of `fps-tcp-own` (manual clock, one lane shape: 256 client hosts, one server host, 64 byte request and response): 130 s at 11,250 per second and 40 s at 90,000 per second on one lane, release build | Flat. Server table 11,253 (the 1 s of TIME-WAIT) and client table 3 at 11,250 per second, from the first to the last second. Timer heap 22,504. No growth in slots. |
| The port counter of `Host::open` wraps every few seconds | same run, counters `port_wraps` and `port_conflicts` | 25 wraps in 130 s at 11,250 per second and 59 in 40 s at 90,000, with **0 conflicts and 0 exhausted**. By arithmetic each client host sees only 3,471 of the 55,536 ports (the stride 256 of 256 hosts and the 55,536 ports have a common factor 16), so one port comes back to one host after about 79 s at the rate of one lane, far beyond the 1 s of TIME-WAIT. |
| The listen backlog of 4,096 and SYN retransmissions | same test with a stall of the lane (no pass for 1 s at 12,000 per second) | The backlog fills and SYNs are dropped (10,215), SYNs are retransmitted, and the stack returns to the offered rate after the stall with no failed session. The stack does not turn a pause into a lasting overload. |
| The stack lock that the lane thread, the session tasks, and the hub share | `fps-datapath/tests/threaded_rate.rs` (ignored probe): two lane threads, two worker runtimes, one hub runtime on in memory links with the wall clock, on the 2 vCPU sandbox shared with other workers, 20,000 to 50,000 sessions per second for 25 to 40 s | No fall, no failure, sockets flat at the offered rate times the TIME-WAIT. Contended lock acquisitions 60k to 125k per second with 1.2 to 1.8 s of waiting per second summed over all threads, and a longest wait of 3 ms. The lock is heavily contended and not starved here. |
| Frames that the kernel drops, handoff drops | the logs of the run | `handoff_dropped` 0, `kernel_rx_dropped` 0, `kernel_rx_ring_full` 0, `kernel_rx_fill_empty` 0 at the end of every lane. These are end of run values only. |

So the remaining distance is outside the pure stack and outside what memory ports have. Leading candidates, with the measurement that separates them. Each needs the counters of this PR on the guest.

1. **The accept path is slower than the connect path, and a full accept queue turns into SYN drops and resets** (evidence: finding 3 above, client established above server accepted for whole seconds, and the order unexpected_reset, then connect_timeout five seconds later). Accept tasks of `Datapath::listen` (one per lane) share the hub thread (a current thread runtime, `engine/fps-agent/src/transport.rs`) with the routing task, and every accept takes the stack lock that the busy lane thread holds. A routed queue of 1,024 per worker that is full resets the session. If this is it: `backlog_pending` on the server host reaches 4,096 and `syn_dropped_backlog` rises first, hub thread CPU is near 100% and its `runq_wait_ns` grows, and the hub's queue depth shows 1,024. **The change then belongs to engine/fps-agent/ (the hub), and this package stops at the trace.** A lighter part in our paths: hand each lane's accepts to the worker without going through one thread.
2. **CPU oversubscription** (8 lane threads that spin, 8 worker runtimes, the hub, and the guard monitor on 8 vCPUs). If this is it: lane `thread_runq_wait_ns` grows, `busy_passes` falls while `sleeps` stays 0, and steal rises. The kernel arm has no lane threads, which is why it does not show it.
3. **Memory held without sessions makes the end state permanent** (finding 5). Separate by the resident size of the process and `MemAvailable` per second: if the process resident size stays at its peak after the live sessions fall, the stack or the allocator keeps it. Our part to test: the `slots` of the connection store and the capacity of the table and heaps never shrink (`HostSizes::slots` against `live`), and a run of `lanes` that ends with `slots` of the peak and `live` near 0 shows it. The fix would be in the stack (release capacity when a host is idle) or in the agent (`malloc_trim`, an allocator that returns memory, a guard that reads the process and not `MemAvailable`).
4. **The first trigger itself** (what makes the rate drop below capacity at 9 s and again 18 s after recovery). With a rate that the system handles for 9 s and then not, and recovery after the work drained, this reads as a metastable failure: a short stall starts retries (SYN retransmissions, the 5 s connect timeout) that add load. The own stack alone recovers from a 1 s stall (above), so the trigger and the amplifier are above it. The counters give the trigger: the first second in which a lane's `pass_max_us` or `thread_runq_wait_ns` jumps, or the hub's queue depth rises.

## Test without root

`engine/fps-tcp-own/tests/steady_rate.rs`, on `fps_backend_afxdp::memory` ports with a `ManualClock` that the test moves:

- `the_rate_and_the_state_are_flat_over_the_second_half`: 45 s (5 times the 9 s of the guest fall, 4.5 times the 10 s of FIN-WAIT-2) at 4,000 per second, three wraps of the port counter, checks that every second of the second half completes 4,000 within 2%, no session failed, no SYN dropped or retransmitted, no port conflict, and that the table, live sessions, timer heaps, and slots of both hosts do not grow over the second half.
- `the_stack_returns_to_the_offered_rate_after_a_stall_of_the_lane`: 12,000 per second (one lane of the guest), a 1 s pause of the lane, a trace of the stall in the counters, then flat again.
- `long_run` (ignored): 130 s at the rate of a guest lane with a line per second (`--release --nocapture`).
- `engine/fps-datapath/tests/threaded_rate.rs` (ignored): the threaded probe above.

**These tests pass before and after, because no fix has been made: the cause was not found in the paths that memory ports reach.** The test is a guard on the stack's own behavior and a harness for a fix that the guest counters point to. It should fail once the cause is in the stack; if the cause is in the hub, the test that proves it belongs to an AGT package.

## Host test

Where: the guest fps-qa06, as root (`bench/qa06/run.sh` calls `sudo -n` itself). It moves `eth1` and `eth2` into two network namespaces for the run and back, as QA-06 does, and changes nothing else. Do these in the checkout of the branch `wp/TRN-41` after the coordinator has applied the agent diff above (the counters need it to show in the log).

1. Build, any user, timeout 1800 s:

```
cargo build --release -p fps-agent
```

2. The 120 s run at 90,000 sessions per second, forced AF_XDP, three repeats, one worker per vCPU, memory guard at its default (about 7 minutes, timeout 900 s):

```
bench/qa06/run.sh /tmp/trn41-120 --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 3
```

3. The 600 s run at the same level (about 11 minutes, timeout 1200 s):

```
bench/qa06/run.sh /tmp/trn41-600 --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 600 --repeat 1
```

4. The profile. In a second shell, start it as soon as the run of step 2 or 3 begins its steady load (the script waits up to 120 s for the process `fps-agent`), and let it sample for the steady time plus 10 s (for step 2, 130 s; the script stops after N seconds, so start it once per repeat or give it 400 s to cover all three). It reads `/proc` once a second per thread and, if `perf` is installed, records `perf record -F 199 -g` on the agent for the same window. Timeout is the seconds plus 120:

```
engine/fps-datapath/results/trn41/threads.sh /tmp/trn41-profile 130
```

Run the profile once with the default workers (one per vCPU) and once with one worker (add `--workers 1` to the `bench/qa06/run.sh` line of step 2, with `--repeat 1`).

Return, for each step: the whole output directory (`tar czf trn41-120.tgz /tmp/trn41-120`), which holds the agent logs, the plans, the per second snapshot files (`*.jsonl.gz`), and the `fps-bench/v1` documents, plus for step 4 `threads.tsv`, `perf-by-thread.txt` (when perf is installed), and `/proc/stat` before and after (`cat /proc/stat` twice, for the steal time). Pass: the run's verdict `pass` and no `refused` in the guard line, `handoff_dropped` 0, no signal exit. A fail is a result: return the whole directory. The `stack lane` lines of the agent log, the new `lock_*` fields, and `backlog_pending` per second are what separate the candidates above.

## Verify the current state

```
cargo test -p fps-tcp-own --test steady_rate
cargo test -p fps-datapath
python3 -I engine/fps-datapath/results/trn41/timeline.py bench/qa06/results/2026-11-29-fps-qa06/steady120 /tmp/out
```

## Decisions taken in this package

- Counters by state cost one pass over the slots, so `OwnStats` (read by the memory guard probe about 100 times a second) carries only sizes, and the counts by state are a separate call.
- The lane thread reads `schedstat` every 4,096 passes and times each busy pass; the cost is two clock reads per pass.
- `Shared::lock` counts contended acquisitions with `try_lock` first, so an uncontended call costs what it did.

## Pitfalls

- A per second snapshot lands at a batch boundary, so single seconds of 78k or 101k for 90k offered are not falls. Use three seconds in a row.
- `stats()` of the stack takes the stack lock, and the guard probe calls `sockets_open()` about 100 times a second per lane. Under load each call waits behind a pass; a lock free `sockets_open` is a follow up.
- A stall of the lane that holds no frames (the SYN never left the queue) leaves no trace; the stall test needs a rate above the backlog.

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-11-29 | claude-t41a7c | claimed #774, round 1 | none | timeline, counters, tests, host commands |
