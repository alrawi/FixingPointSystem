# Handoff TRN-41 The AF_XDP session rate holds for 120 s and closes on the kernel backend

| Field | Value |
|---|---|
| Issue | #774 |
| Branch | `wp/TRN-41` |
| Pull request | #777 |
| Status | in progress (round 2: the event of repeat 3, the thread split, the cause as far as the data shows, the changes and their owners) |
| Progress | 55% (round 2 of the package) |
| Current holder | none: the lease of claude-t41a7c ran out at 11:12Z and the round 2 worker could not renew it (`claim` says not claimable, `takeover` was refused by the sandbox); the round 2 commit is local and not pushed |
| Last verified commit | 0bd45bea (the guest results) plus the round 2 commit |

## Goal

The forced AF_XDP backend passed 90,000 sessions per second for 10 s on fps-qa06 and completed 33,019 per second over 120 s with 63% failed. Say at which second the rate falls and which counter moves first, find the cause, remove it, then remove our part of the distance to the kernel backend. A cause in `engine/fps-agent/` stops at the trace: an AGT package carries that change.

## Plan

- [x] 1. The first timeline, from the committed files of the run of 2026-11-29 (`engine/fps-datapath/results/trn41/`).
- [x] 2. The missing counters in `HostCounters`, `OwnStats`, `LaneStats`, `Monitor`.
- [x] 3. The test without root on `fps_backend_afxdp::memory` ports.
- [x] 4. Host test commands (below).
- [x] 5a. The guest run of the counters (coordinator, 2026-11-29, `guest-2026-11-29b/`), the event of repeat 3, the thread split.
- [ ] 5b. The cause (named as far as the data goes, round 2; the trigger needs the per-thread series of one event), the change, each change measured alone.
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

## Round 2: the guest runs at f52d1fe2, the event of repeat 3, the cause as far as it goes

Files: `engine/fps-datapath/results/trn41/guest-2026-11-29b/` (the coordinator's runs), `engine/fps-datapath/results/trn41/event.py` (reads them; its output is `guest-2026-11-29b/event-r3.txt`), `perf_split.py`, and the tests named below. The coordinator's reading is in the comment of PR #777 of 2026-11-29 10:24Z.

### What the files are, and what they are not

- `profile/perf-by-thread.txt` is **empty (0 bytes)**, so there is no perf split. `threads.sh` runs `perf record -p` as the user and the agent runs as root (`bench/qa06/run.sh` uses `sudo -n`), which fails, and `perf-record.log` was not returned. The thread split below comes from `threads.tsv` and `/proc/stat`, and it cannot divide the lane threads into kernel send and receive, own stack, handoff, and splitter.
- `profile/threads.tsv` holds **105 s of one run** (one agent process, seconds 0 to 104, from about 19 s into a run to about 123 s), not 420 s, and it is not the run of repeat 3: its lane CPU is flat to the last second, where repeat 3 changed at 121 s. So there is **no per-thread series (hub, workers) of any event**.
- The agent prints **78 of 126 `stack second` lines** for repeat 3 (79, 78, 78 and 385 of about 605 in the other runs). `next_stack = now + 1 s` in `engine/fps-agent/src/run.rs` runs ahead of the 1 s tick `next`, so a tick whose `now` falls a few milliseconds early skips the line. The lines of the event are at 121, 123, 124 and 126 s, and the snapshot files (every second) are the finer view.

### 1. The event of repeat 3, second by second

Snapshots (`jsonl.gz`, one per second; index 121 is 09:53:40; the load ends at 125 s):

| Snapshot | Client started | Client established | Server accepted | Client live | Server live | Failures |
|---|---|---|---|---|---|---|
| 120 | 89,877 | 89,906 | 90,001 | 23 | 33 | none |
| **121** | 78,308 | 75,238 | 85,915 | **3,093** | 25 | none |
| **122** | 101,116 | 72,892 | **56,322** | **31,317** | 1,030 | unexpected_reset 1,796 |
| 123 | 70,012 | 55,600 | 55,032 | 45,729 | 477 | unexpected_reset 457 |
| 124 | 27,923 | 65,994 | 67,336 | 7,658 | 2 | unexpected_reset 1,807 |
| 125 | 2,851 | 10,189 | 581 | 320 | 0 | unexpected_reset 402 |

The started count of 78,308 then 101,116 is the snapshot batch effect that the earlier rounds describe (runs 1 and 2 have the same pair at 73 and 76 s, with nothing else moving); the other columns are not. The 4,462 failures are all `unexpected_reset` and equal the sum of the column.

`stack second` lines (8 lanes summed; rates between printed lines):

| t (s) | Lane CPU (vCPU) | Lane run queue wait (s/s) | Lock wait (s/s) | Longest pass (us) | Backlog pending | Accept queued | Accept waiters | SYN retransmits /s | SYNs dropped at backlog /s | Client live sides | RSS (MiB) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 117 | 5.91 | 1.41 | 4.43 | 3,975 | 56 | 48 | 2 | 0 | 0 | 471 | 475 |
| 119 | 5.89 | 1.49 | 5.47 | 3,975 | 46 | 40 | 2 | 0 | 0 | 624 | 474 |
| 121 | 5.82 | 1.59 | 6.17 | 3,975 | 16 | 6 | 5 | 0 | 0 | 677 | 474 |
| **123** | 5.69 | 1.51 | 4.98 | **9,636** | **27,413** | **27,402** | **0** | 2,468 | 6,432 | 36,596 | 1,669 |
| 124 | 5.58 | 1.27 | 4.15 | 9,894 | 25,720 | 25,696 | 0 | 58,065 | 70,269 | 47,555 | 2,243 |
| 126 | 3.02 | 0.55 | 2.11 | 9,894 | 0 | 0 | 8 | 18,076 | 8,170 | 336 | 2,389 |

What the two views say, in order:

1. **No lane or CPU counter moved before the sessions did.** Lane CPU, lane run queue wait, lock wait, slow passes, and the longest pass stay in their steady band to 121 s (lock wait 6.17 at 121 is inside the band of 3.8 to 6.2 of the 20 s before; 6.22 occurred at 95 s with no event). They change only after: the longest pass goes to 9.6 ms and the slow passes from 24 to 242 a second with the 27,000 queued sessions.
2. **The first counters to move are on the application side.** Snapshot 121: 3,000 sessions live on the client; snapshot 122: the client establishes 72,892 and the server accepts 56,322, so the stacks complete handshakes that the application does not take (16,570 in that second), and the accept queue of the stacks is 27,402 a moment later with **0 accept waiters** where it has 1 to 7 of 8 in steady state (an accept task is parked on an empty queue; none is parked when the queue holds 27,000, so the accept tasks are not polling). 27,402 is 0.3 s of the offered rate.
3. **Then the amplifier.** Backlog 4,096 a lane (32,768 at 8 lanes) is 84% full, SYNs are dropped (6,432, then 70,269 a second), the client stacks retransmit them (58,065 a second at 124 s, against 70,269 dropped: most of the SYNs that arrive at the full backlog are retransmissions) because the initial and minimum retransmission timeout of the stack is 200 ms (`OwnConfig::rto_us`, `min_rto_us`; RFC 6298 asks for 1 s), the client has 47,000 live sides, and the resident size grows 1.7 GiB in two seconds. Resets begin at snapshot 122.
4. **The goodput falls while it lasts.** The server completes 55,000 to 67,000 sessions a second (snapshots 122 to 124) against 90,000 before and 97,000 that the 7% idle CPU implies, so a backlog does not drain while the offered rate stays. In 124 the load had already begun to end (27,923 started) and the server still took only 67,000, so the capacity of the overloaded system is about 60 to 75% of the capacity of the steady one. The load ended at 125 s and the backlog was gone by 126 s; with a load of 125 s more the run would not have returned.
5. **Which thread moved first is not in the data.** The hub and the workers have no per second series for this run (see above), and the lane lines are 2 s apart across the event. The lane aggregates say that the lanes were not the first to slow; the accept tasks (on the hub thread) and the workers are where the queue grew. That is a reading of where a queue forms, not a measurement of a stalled thread.

### 2. The thread split of a passing run (`profile/threads.tsv`, seconds 1 to 103, one run of 120 s)

| Thread group | vCPUs used | Run queue wait (s/s) | Wait as a share of the time that it wanted a CPU | Wake ups a second |
|---|---|---|---|---|
| Lane threads (8) | 5.93 | 1.44 | 20% | 203,000 |
| Hub (1) | 0.22 | 0.32 | 59% | 30,000 |
| Workers (16, 8 server and 8 client side) | 1.25 | 2.65 | 68% to 70% | 246,000 |
| Memory guard monitor, agent main | 0.01 | 0.01 | | 170 |
| **Total** | **7.41 of 8** | | | |

`/proc/stat` over the 600 s run (`t41-stat-mid.txt` to `t41-stat-after.txt`): user 63.5% (5.1 vCPUs), system 15.7% (1.3), softirq 13.8% (1.1), idle 7.0% (0.56), steal 0.2%. The busy part (7.44 vCPUs) equals the sum of the thread times (7.41), so the softirq time of the copy mode receive is inside the lane thread times. The kernel part is 2.4 vCPUs, 32% of the busy time, and the user part 5.1.

The split that the package asks for, as far as the files give it:

| Part | Share of the busy CPU (7.4 vCPUs) | Source |
|---|---|---|
| Lane threads: copy mode kernel send and receive, own stack, handoff, splitter, idle spin | 80% (5.93 vCPUs) | threads.tsv. Not divisible without perf. The kernel time of the whole guest is 2.4 vCPUs, mostly in the lane threads (the `sendto` of copy mode runs inside the stack lock) |
| Session layer (workers) | 17% (1.25 vCPUs) | threads.tsv |
| Hub | 3% (0.22 vCPUs) | threads.tsv |
| Idle spin | at most about 0.6 vCPUs (8%) | 870 sleeps a second a lane, each after a spin of 256 empty passes of about 0.35 us (`empty_pass_cost`, memory ports; AF_XDP is higher) is 78 ms a lane; the spin that ends in work and no sleep is not counted anywhere (`passes` is not in the log line) |
| Idle CPU | 0.56 vCPUs | /proc/stat |

What matters in it: the lanes almost never idle (they sleep about 8% of the time: 870 sleeps a second of about 100 us), the workers and the hub spend two thirds of their time waiting for a CPU (a wake up waits about 10 us, 203,000 + 30,000 + 246,000 wake ups a second), and the stack lock is the other queue (per stack 43,000 contended acquisitions a second, 12.7 us mean wait, 4 to 6 s a second over 8 stacks). The machine has 7% headroom, so there is no slack for a stall.

### 3. Is it the 2026-11-29 collapse?

| | Deciding run (steady120, 90,000/s) | Repeat 3 of 2026-11-29b |
|---|---|---|
| First counter | server accepted 81,755 of 90,100 (snapshot 10), client live 166 to 7,801, no failure | server accepted 56,322 against 72,892 established (snapshot 122), client live 23 to 3,093 to 31,317, no failure at 121 |
| Failures, in order | `unexpected_reset` 2 s later, `connect_timeout` 5 s after the first stall, `expect_timeout`, then `internal` (memory guard) | `unexpected_reset` 1 s later; `connect_timeout` would come 5 s later and the load ended |
| Recovery | after 47 s, when the live sessions had drained; fell again 18 s later; then 45 s with 0 completed | the load ended 4 s after the start; the backlog was gone in 1 s |
| Memory | peak live 413,673, guard refusals 5.7 million, the memory outlived the sessions | peak live 53,465, RSS 470 MiB to 2.4 GiB, 0 refusals |
| Steal | 0.0% (`summary.md` of 2026-11-29, the steady run) | 0.1 to 0.2% |

The order of events is the same, and the capacity argument (goodput of 60 to 75% under overload) explains why the deciding run did not recover while the load stayed. So **repeat 3 is consistent with the deciding run starting at the end of its load and not recovering**, but the files cannot prove it: the deciding run has no counters of the stacks, hub, or threads, and its start (9 s) came much earlier than repeat 3's (121 s). The rate of events differs: 2 falls in 120 s on 2026-11-29, 1 in 975 s of load now. Steal does not explain it (0.0% then, 0.1% to 0.2% now), and the coordinator found no code difference except the TRN-19 example and the round 1 counters, so the counters themselves (two clock reads a busy pass, a `try_lock` before each lock) are one difference that is not excluded, and the machine's other tenants are another (`README.md` of that run notes a shared physical host). The deciding run's end state needs a second factor, the memory guard at 413,673 live sides, which repeat 3 did not reach (53,465).

### 4. The cause, as far as the data shows it

1. **Not the stack on its own.** The accept stall model (below) shows the own stack holds, drops, and retransmits correctly and returns to the offered rate; the time that it needs is the backlog over the headroom.
2. **A metastable overload with little headroom.** The machine is 93% busy at 90,000 sessions a second. Any stall of the application side of a few hundred milliseconds (the accept tasks and workers wait for a CPU behind eight lane threads that never sleep) fills the accept queue, the full backlog makes SYNs drop, the 200 ms retransmission timeout re-offers them, resets and growth of memory cost more CPU, and the goodput falls below the offered rate. The recovery time is the backlog divided by the headroom, and it is infinite while the goodput is below the offered rate.
3. **What starts the stall is not known.** No thread's CPU or run queue wait moved before the sessions did, in the data that exist; the per thread series of an event does not exist. Candidates: the hub thread (one `current_thread` runtime serves the 8 accept tasks and the routing, 30,000 wake ups a second, waits 59% of its wanting time for a CPU), a worker, a lane, or the guest (steal). Which one is the measurement of the next run.
4. **The hub of `engine/fps-agent/src/transport.rs` is where the data point first, and it is outside TRN.** The accept path (8 accept tasks and `serve_tcp` on one thread, `QUEUE` of 1,024 a call that resets the session when full) is the only place of the path that a queue of 27,000 can form without a lane counter moving, and the failures are resets. This is not proved. A stalled worker alone would not show this picture: `Port::route` never waits on a worker (it uses `try_send` and resets on a full queue), so a worker stall gives resets, not a stack accept queue. The vetting agent read it so on 2026-11-29; AGT-32 measures it.

### 5. The change and its owner

**No change to engine/fps-tcp-own, engine/fps-datapath, or engine/fps-backend-afxdp in this round**, because the data do not name a part of the TRN path that causes the first stall, and each candidate lever there is a change of behavior that this round cannot measure alone (the lane threads are 80% of the CPU and perf did not run). What this round adds in the TRN paths is the model test, the probe knobs, and the tooling (`perf_split.py`, the `threads.sh` note). The owners:

**AGT (the vetting agent carries it; this package does not edit engine/fps-agent/):**

A. *Instrumentation first, no behavior change* (`engine/fps-agent/src/run.rs`, `transport.rs`). Without it the next run cannot say which thread stalled.
   1. `run.rs`: print the `stack second` line every second. Replace `next_stack = now + Duration::from_secs(1)` by `next_stack += Duration::from_secs(1)` (and `next_stack = now` when it falls more than 1 s behind), so a tick that runs a few milliseconds early no longer skips a line (65% of the lines were printed).
   2. `stack_second`: add `passes` (`sum(|s| s.lane_loop.passes)`), so empty passes are `passes` minus `busy_passes`, and the idle spin is measured and not estimated.
   3. Hub and worker thread times: each of the hub thread and the worker threads calls `fps_datapath::thread_times()` (it reads `/proc/thread-self/schedstat` of the calling thread) every 250 ms from a task on its own runtime and stores `cpu_ns`, `runq_wait_ns`, `slices` in atomics; `stack_second` prints `hub_cpu_ns hub_runq_wait_ns hub_slices` and the sums for the workers.
   4. Hub counters in `transport.rs`: `routed`, `reset_queue_full` (the `Err` of `port.route` with the queue of 1,024 full), `reset_no_call` (the grace of 2 s expired), the largest queue depth of a call in the second, and `hub_lag_max_us`: a task on the hub runtime that sleeps 1 ms in a loop and records the largest `actual - 1 ms` in the second. That is a direct measure of a stalled hub thread. Print them in the `stack second` line.
B. *The behavior change, chosen by the result of A.* If `hub_lag_max_us` rises to 20 ms or more in the second before `server_accept_queued` rises, the hub is the first stall: serve each lane's accept task and routing on its own `current_thread` runtime (one thread per lane or per two lanes), so one stalled thread stalls one lane, and let a call take from every lane's queue; consider a queue deeper than 1,024 (a reset of an accepted session costs a client its session, and the 27,000 queued sessions that the stacks completed are already past the point where a reset helps). If the hub lag stays small and a worker's `runq_wait_ns` leads, the cause is CPU contention: run fewer lane threads than vCPUs (6 of 8) or lower their priority, so that the workers and the hub get a CPU, and measure the rate that holds. Expose these as agent flags (below) so each can be measured alone.
C. *Flags so each lever is measurable alone on the guest*: `--lane-spin-passes N`, `--lane-idle-sleep-us N` (`DatapathConfig::spin_passes`, `idle_sleep`), `--tcp-backlog N`, `--tcp-rto-ms N` (`OwnConfig::backlog`, `rto_us`, `min_rto_us`), and `--lanes N`. The agent passes the defaults today (`grep spin_passes engine/fps-agent/src` finds nothing).

**TRN (this package, next round, after A shows which thread):**

| Candidate in the TRN paths | Evidence | Expected effect | What decides it |
|---|---|---|---|
| Take the copy mode `sendto` and `recvfrom` kicks out of the stack lock (`kick_tx` runs inside `pump` under the lock) and bound the lock hold per pass | 43,000 contended acquisitions a second per stack, mean wait 12.7 us, 4 to 6 s of waiting a second over 8 stacks, longest pass 3.9 ms (9.9 ms in the event) | Fewer wake ups of the workers and the hub, more headroom | `lock_wait_ns` and the workers' run queue wait on the guest with the change alone |
| Initial SYN and SYN-ACK retransmission timeout of 1 s with backoff (RFC 6298), keeping 200 ms for data | 58,065 SYN retransmits a second, against 70,269 SYNs dropped at the full backlog | Smaller amplifier; the time to drain stays backlog over headroom | the model test of this round with `RTO`, then the guest event rate |
| `spin_passes` below 256 | at most 0.6 vCPUs of spin at 90,000 a second; TRN-19 on this guest: the lane idle policy beat busy polling (475,000 to 497,000 frames a second on 1.2 cores against 59,000 to 431,000 on 8); on 2 sandbox CPUs at 10,000 a second, spin 32 cut the lane CPU 40% and the lock wait 36% and completed the same rate | up to 0.6 vCPUs of headroom (8% of the machine) | flag C and `passes` in the log line; the cost is the latency of a lane that sleeps with frames waiting |
| Lane owned stack with a command queue in place of the shared lock | the same lock numbers | the largest, and a redesign | only after the first row is measured |

### 6. The model that shows the stack alone (no root, `engine/fps-tcp-own/tests/steady_rate.rs`)

`accept_stall_probe` (ignored; `RATE=12000 CAP=13000 STALL_MS=400 SECONDS=30 cargo test --release -p fps-tcp-own --test steady_rate accept_stall_probe -- --ignored --nocapture`): one lane at 12,000 a second, the application side takes `CAP` a second, and it takes none for `STALL_MS` from second 5. Release build, manual clock, connect timeout 10 s:

| Stall | Accept capacity | Backlog full for | SYNs dropped | Failed sessions | Back to 12,000 a second |
|---|---|---|---|---|---|
| 400 ms | 13,000 (8% headroom) | 1 s | 1,305 | 0 | second 10 (5 s) |
| 600 ms | 13,000 | 4 s | 10,979 | 0 | second 12 |
| 1,000 ms | 13,000 | 8 s | 42,779 | 0 | second 17 |
| 1,000 ms | 12,500 (4%) | 13 s | 59,903 | 2,102 at second 18 (connect timeout) | after second 24 |
| 1,000 ms | 12,200 (1.7%) | not drained at second 23 | 78,273 | 4,642 and more | later than second 40 |

The regular test `a_stall_of_the_accept_path_drains_at_the_rate_of_the_headroom_and_fails_no_session` keeps the first row (400 ms, 8%): the backlog reaches 4,000, no session fails, and the rate is flat again by second 11. It passes before and after this round, because the round changes no behavior: it is a guard on the stack and the harness for the change that the guest result chooses. The table is the argument of section 4 in numbers: the same stall costs 5 s of drain at 8% headroom and more than 40 s at 1.7%, and the guest has about 7%.

`engine/fps-datapath/tests/threaded_rate.rs` (ignored) takes `SPIN` and `SLEEP_US` now. `RATE=10000 SECS=14 LANES=2 WORKERS=2`, two sandbox CPUs, memory links, over seconds 2 to 13: spin 256 used 12.6 lane CPU seconds and 10.6 s of lock wait, spin 32 used 7.5 and 6.8, spin 4 used 5.7 and 4.1, all at 10,000 a second with no failure. This is a sandbox figure at a low rate (the lanes idle), not a guest figure.

## Acceptance status

| # | Item | Status | Evidence and what is open |
|---|---|---|---|
| 1 | The results hold the timeline and the cause; the test without root fails before the change and passes after it | **Open** | The timeline is in (round 1 and `event-r3.txt`). The cause is named as far as the data goes (section 4) and not to a part: the first stall is not identified. No change was made, so no test can fail before and pass after. The tests that exist pass before and after |
| 2 | 120 s three times at the highest level that passes in three of three ladders; each run passes by the bar, no signal, no guard refusal, `handoff_dropped` 0, kernel counters in the results | **Not met at f52d1fe2** (vetting agent, 2026-11-29): repeat 3 passed the bar with an overload event in it, and the item now requires no overload event | 90,000 passed 3 of 3 ladders of 10 s (88,575 to 90,079), 94,868 failed once (the refine level) and 100,000 failed in all 3, so 90,000 is the highest level that passes in 3 of 3 and the next tested level is 5.4% above it. The three runs of 120 s pass (0, 0 and 4,462 of 11,028,574 failed, bar 0.1%), exit 0, refused 0, `handoff_dropped` 0, kernel counters in `summary.md` and the logs. But 1 of 4 runs here and the deciding run had the event, so the level is not sustained with margin: 2 falls in 5 runs of 120 s or more at this level |
| 3 | 600 s at that level passes and the live sides, the stack's connections by state, and the least available memory are flat over its second half | **Met** | 54,230,712 sessions, 0 failed, peak live 1,130, least available 14,737 MiB. The two quarters of the second half (stack lines 300 to 450 s and 450 to 600 s): client live max 852 and 787, server table 90,694 and 90,880, server timer heap 181,369 and 181,756, slots 93,288 and 93,337, RSS 491,236 and 492,480 KiB |
| 4 | Throughput, concurrency, and TLS rows of the AF_XDP arm not below the run of 2026-11-29 by more than 10%; `handoff_dropped` 0 at every level | **Not run** | The new runs are `session_rate` only. The counters add one clock read and one atomic add per busy pass, so a change is not expected, and it is not measured |
| 5 | The level that each backend holds for 120 s on the same commit in one session, and the ratio | **Not run (coordinator)** | The kernel arm held 100,000 for 120 s on 2026-11-29 (a different commit). At 90,000 against 100,000 the ratio is 0.90 and it rests on a level that fell in 2 of 5 runs of 120 s. It needs both backends on one commit in one session, and the AF_XDP level should be the one that holds in every run of that session |

## Host test for the next run (after the agent change A)

Do these on the guest as in "Host test" below, in the checkout of the branch with the agent change applied. The new elements: the profile runs under sudo (the agent is root), a long run to catch an event with the per thread series, and a perf run of its own.

1. The long run with the per thread series. `threads.sh` samples one agent process, so use one process of 1,800 s (about 31 minutes; an event happened once in 975 s of load, so repeat if none shows) and run the sampler without perf. Start both, the sampler after the run starts. Timeouts 2,100 s each:

```
bench/qa06/run.sh /tmp/trn41-1800 --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 1800 --repeat 1
sudo env TRN41_PERF=0 engine/fps-datapath/results/trn41/threads.sh /tmp/trn41-1800-profile 1840
```

   Return `/tmp/trn41-1800` and `/tmp/trn41-1800-profile/threads.tsv`. If an event happens, read it with `engine/fps-datapath/results/trn41/event.py` (`--run /tmp/trn41-1800/af_xdp --stem session_rate-90000.both --lo S --hi S --threads /tmp/trn41-1800-profile/threads.tsv`, with the seconds of the event), and compare the hub, worker, and lane columns at the second before `server_accept_queued` rises.

2. The perf split. 125 s at 90,000, sampler under sudo with perf, start it a few seconds after the run starts. Timeouts 400 s:

```
bench/qa06/run.sh /tmp/trn41-perf --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1
sudo engine/fps-datapath/results/trn41/threads.sh /tmp/trn41-perf-profile 125
python3 -I engine/fps-datapath/results/trn41/perf_split.py /tmp/trn41-perf-profile/perf-by-thread.txt
```

   Return `perf-record.log`, `perf-report.log`, `perf-by-thread.txt`, and the output of `perf_split.py` (its rules were tested on a synthetic perf report only; edit `RULES` when symbols land in `other`). With one worker add `--workers 1`.

3. Each TRN or AGT change alone: the same command as step 1 of "Host test" (3 x 120 s) on the commit with one change, against the four runs of `guest-2026-11-29b/` as the baseline, and read `lane_cpu_ns`, `lane_runq_wait_ns`, `lock_wait_ns`, `server_accept_queued`, and the failures.

## Not verified in round 2

- Which thread stalled first in repeat 3, and what starts a stall: no per thread data of an event exists.
- The perf split: the file is empty.
- That the deciding run and repeat 3 are one mechanism: the deciding run has no stack counters.
- That the hub resets are the `unexpected_reset` failures: they fit (the failure count equals the resets that the clients saw) and no hub counter exists yet.
- Every TRN lever in section 5: none was changed or measured on the guest.
- Throughput, concurrency, and TLS rows, and the ratio of the two backends.
- CI: the commit was not pushed, because the lease could not be renewed.

## The cause: what is known, and what is not (round 1; Round 2 above supersedes it)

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

4. The profile. In a second shell, start it as soon as the run of step 2 or 3 begins its steady load (the script waits up to 120 s for the process `fps-agent`), and let it sample for the steady time plus 10 s (for step 2, 130 s; the script stops after N seconds, so start it once per repeat or give it 400 s to cover all three). It reads `/proc` once a second per thread and, if `perf` is installed, records `perf record -F 199 -g` on the agent for the same window. Timeout is the seconds plus 120. Run it with sudo (round 2: the agent is root, and `perf record` failed for the user, which left `perf-by-thread.txt` empty):

```
sudo engine/fps-datapath/results/trn41/threads.sh /tmp/trn41-profile 130
```

Run the profile once with the default workers (one per vCPU) and once with one worker (add `--workers 1` to the `bench/qa06/run.sh` line of step 2, with `--repeat 1`).

Return, for each step: the whole output directory (`tar czf trn41-120.tgz /tmp/trn41-120`), which holds the agent logs, the plans, the per second snapshot files (`*.jsonl.gz`), and the `fps-bench/v1` documents, plus for step 4 `threads.tsv`, `perf-by-thread.txt` (when perf is installed), and `/proc/stat` before and after (`cat /proc/stat` twice, for the steal time). Pass: the run's verdict `pass` and no `refused` in the guard line, `handoff_dropped` 0, no signal exit. A fail is a result: return the whole directory. The `stack lane` lines of the agent log, the new `lock_*` fields, and `backlog_pending` per second are what separate the candidates above.

## Verify the current state

```
cargo test -p fps-tcp-own --test steady_rate
cargo test -p fps-datapath
python3 -I engine/fps-datapath/results/trn41/timeline.py bench/qa06/results/2026-11-29-fps-qa06/steady120 /tmp/out
python3 -I engine/fps-datapath/results/trn41/event.py engine/fps-datapath/results/trn41/guest-2026-11-29b
cargo test -p fps-tcp-own --test steady_rate
cargo test --release -p fps-tcp-own --test steady_rate accept_stall_probe -- --ignored --nocapture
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
| 2026-11-29 | claude-round2 | round 2 (analysis, accept stall model, tooling) | local commit, not pushed | the lease had run out and could not be renewed: `claim` says not claimable, `takeover` was refused by the sandbox |
