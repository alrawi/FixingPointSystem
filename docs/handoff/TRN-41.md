# Handoff TRN-41 The AF_XDP session rate holds for 120 s and closes on the kernel backend

| Field | Value |
|---|---|
| Issue | #774 |
| Branch | none open (round 4: change 2 #793, step 1 #800 and #803, step 2 #802 and the change 3 records #808 are merged; change 3 #804 is closed unmerged, branch `wp/TRN-41-c3b` kept) |
| Pull request | next: step 4 (lane timer slack); rounds 1 to 3: #777, #790 |
| Status | closed 2026-12-14: level of record 140,000 on fps-qa06; the closing run decided TRN-31 (rule C met, 1.71); raw files and the cause statement in `engine/fps-datapath/results/trn41/guest-2026-12-14-closing/` |
| Progress | the package is at 80% |
| Current holder | claude-t41s4 (step 4 PR), then the coordinator for the session |
| Last verified commit | 15b6b4c0 (main), the step 4 head on `wp/TRN-41-s4` |

## Goal

The forced AF_XDP backend passed 90,000 sessions per second for 10 s on fps-qa06 and completed 33,019 per second over 120 s with 63% failed. Say at which second the rate falls and which counter moves first, find the cause, remove it, then remove our part of the distance to the kernel backend. A cause in `engine/fps-agent/` stops at the trace: an AGT package carries that change.

## Plan

- [x] 1. The first timeline, from the committed files of the run of 2026-11-29 (`engine/fps-datapath/results/trn41/`).
- [x] 2. The missing counters in `HostCounters`, `OwnStats`, `LaneStats`, `Monitor`.
- [x] 3. The test without root on `fps_backend_afxdp::memory` ports.
- [x] 4. Host test commands (below).
- [x] 5a. The guest run of the counters (coordinator, 2026-11-29, `guest-2026-11-29b/`), the event of repeat 3, the thread split.
- [ ] 5b. The cause (named as far as the data goes, round 2; the trigger needs the per-thread series of one event), the change, each change measured alone.
- [x] 5c. Round 3: change 1 (the session addresses without the stack lock) and the lock figures by caller (below). The guest runs are in (`guest-2026-11-30-r3/`, `guest-2026-11-30-spin32/`): every run passed with 0 failed, change 1 lowers `lock_contended` by 8% (no flag) and 12% (spin 32) across two sessions, and the lane pass holds each stack about 0.44 s of every second (below, and the README of the results).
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

## Round 3: the addresses without the lock, and who waits for and who holds the lock

Rounds 1 and 2 are merged (PR #777), and AGT-32 (PR #788) gave the agent's `stack second` line the hub and thread figures and the settings flags. The decision log of 2026-11-30 (`2026-11-30T1800-decision-agt-32-accepted-stack-locks-spin-diagnostic.md`) names the stack locks as where the hub and the server workers block, and asks for the first change alone (the addresses), and for the wait and the hold of the lock by caller.

### What the spin 32 diagnostic says (agent at 1b7d4754, `--agent-flag lane-spin-passes=32`; the files are committed in `engine/fps-datapath/results/trn41/guest-2026-11-30-spin32/`, and the table below was recomputed from their logs in round 3)

Per second over seconds 20 to 115 of the runs of 120 s at 90,000, default 256 against spin 32:

| Figure | Spin 256 | Spin 32 |
|---|---|---|
| Lane CPU (vCPU) | 5.88, 5.88, 5.91 | 4.32, 4.36, 4.37 |
| Hub run queue wait (s/s) | 0.31 | 0.20 to 0.21 |
| Server worker run queue wait (s/s) | 1.21 to 1.22 | 1.22 to 1.24 |
| Client worker run queue wait (s/s) | 1.44 to 1.45 | 1.42 to 1.46 |
| `lock_contended` (a second) | 369,000 to 382,000 | 431,000 to 433,000 |
| Hub busy (s/s) | 0.83 to 0.84 | 0.93 to 0.94 |
| Slow lane passes (a second) | 10 to 14 | 0.3 to 1.0 |
| Longest lane pass | 3.8 to 5.3 ms | 2.0 to 2.5 ms |
| Hub lag, longest | about 10.5 to 11.5 ms | 4.1 to 13.4 ms (mixed) |

All three runs at 90,000 passed with 11,028,574 sessions and 0 failed, and the one run of 60 s at 100,000 with spin 32 passed (6,253,449, 0 failed). At 100,000 with the default the lane CPU was 5.78 vCPU, the hub run queue wait 0.28, 36 slow passes a second, the longest pass 4,060 us, and the hub busy 0.93; with spin 32 it was 4.42, 0.22, 0.7, 3,877 us, and 0.96. One run at 100,000 decides nothing, because the fall of 100,000 starts at a second that no run predicts (second 41 of the earlier run).

Reading, checked against the figures:

- **Holders that lost their CPU explain the long passes.** Freeing 1.5 vCPUs took the slow passes from 10 to 14 a second to under 1 and halved the longest pass. A pass that took 4 ms with the lock held was a lane thread that the scheduler took off its CPU, not 4 ms of work. This holds for the slow passes and for the longest pass in the table. It does not remove the passes of 2 ms (what remains may be work under the lock, such as the `sendto` of copy mode, or a lane thread that still lost its CPU, and the figures cannot tell which until the hold is its own figure).
- **The worker run queue wait did not move at all, with 1.5 vCPUs more idle.** If the workers waited for a CPU because the machine was short of CPU, freeing 1.5 of 8 vCPUs would have shortened it. It did not (1.22 to 1.24 against 1.21 to 1.22). So the run queue wait of the workers is not a shortage of CPU in the sense of the lanes taking it. Candidates that this package cannot separate: wake up latency of a vCPU that halted (the guest counts the time between the wake up and the dispatch as run queue wait), a worker sharing a CPU with the lane thread of its own queue, or the workers' own work. It is a cost of the wake ups, and the lock is the thing that produces a wake up per call.
- **The lock is busier for the hub, not less busy.** `lock_contended` rose 15% and the hub's busy time rose from 0.84 to 0.93 s/s on the same CPU (0.22) and a shorter run queue wait. The time of the hub that is not CPU and not run queue wait is about 0.5 s/s (0.93 minus 0.22 minus 0.20), so about half a second of every second the hub spends in a task that is blocked. The stack lock is where its tasks block (it takes it in `accept`, which polls under the lock), but the figures do not say which lock call. Shorter and more frequent holds by the lanes (a lane that sleeps after 32 empty passes comes back sooner to take the lock again) fit a higher count of contended calls. The reading "the hub is lock bound and not CPU bound" fits, and it is not proved: the wait of the hub's accept calls at each lane (`Accept` below) is the figure that proves or disproves it.
- **The hub lag did not improve in a way that a run can show** (4.1 to 13.4 ms against 10.5 to 11.5 ms): the best repeat is much better and the worst is worse. The change in the hub's lag that a thinner spin buys is not established by three runs.

So the spin stays a lever for the CPU (1.5 vCPUs are freed with no failed session) and not yet for the headroom of the hub. Change 1 is not a CPU change: it removes two of the three lock calls that the hub makes for one session, and it removes two of the calls that the client connect path makes.

### Change 1: the addresses of a session without the stack lock

`OwnSession` keeps its local and peer address (`engine/fps-tcp-own/src/lib.rs`). `connect` reads them in the lock that opens the connection (the connection exists, its ephemeral port is chosen), and `accept` reads them in the lock that takes the session from the queue. `local_addr()` and `peer_addr()` then read a field. Before, each call took the stack lock: the hub took it three times for an accepted session (the `accept` poll, `peer_addr()` in `Listener::accept` of `engine/fps-datapath/src/lib.rs`, and `session.local_addr()` in the accept task of `engine/fps-agent/src/transport.rs`), and the client connect path two more times (`local_addr()` and `peer_addr()` after `connector.connect` in `transport.rs`). Now the hub takes it once for the accept; the connect path none for the addresses.

- Behavior: unchanged for a live session. After `SessionIo::abort` the calls still return `NotConnected`. After the connection closed and its slot was freed, the calls return the addresses (before, they returned `NotConnected` once the handle was stale; the test checks this after a reset of the server side). `accept` skips a popped handle whose addresses are gone and takes the next one, where it returned `NotConnected` and so ended the lane's accept task in `Datapath::listen`. No caller in the tree depends on the old error: the places that read them (`Listener::accept` and the two in `transport.rs`) do so right after the accept or connect.
- Test (no root): `the_addresses_of_a_session_need_no_lock_of_the_stack` in `engine/fps-tcp-own/src/lib.rs`. The test holds the lock of the stack and asks all four addresses of a connected pair from another thread. It **fails before** the change (the reader waits for the lock, `recv_timeout` of 2 s expires, "the addresses were returned while the lock was held"; checked by restoring the locking `addrs()` on this commit) and **passes after**. The test of the first round that read them with the lock free (`engine/fps-tcp-own/tests/api.rs`) passes before and after, which is the check that the values did not change.
- The change is commit 6307026c alone (nothing else of this round), so the host test below can measure it alone.

### The lock figures (change 2, counters only, no change of behavior)

`engine/fps-tcp-own/src/lockstat.rs`, `Shared::lock(caller)`, `OwnStats::locks`:

- Five kinds of caller (`LockCaller`): `Pass` (the lane thread's `pump`, and the `drive` task of tests), `Accept` (`accept`, `listen`, `unlisten`, the cancel of a dropped accept: this is the hub thread), `Connect` (opening a connection and polling it until the handshake finishes), `Session` (read, write, shutdown, abort, drop), `Monitor` (`counters`, `stats`, `state`, and the read of the maxima). The address calls are not a kind any more: they take no lock after change 1. A stack is one lane's stack, so "by lane" is one `OwnStats` per `LaneStats`.
- For each kind (`LockStats`): `calls`, `contended` (found the lock taken), `wait_ns`, `wait_max_ns` (since the start), `holds`, `hold_ns`, `hold_max_ns` (since the start), and `hold_hist` (16 buckets: under 1 us, then 1 to 2, 2 to 4, up to 4,096 to 8,192 us (bucket 13), 8,192 to 16,384 us (bucket 14), and 16,384 us and over (bucket 15); `hold_bucket`). The wait is measured only when `try_lock` finds the lock taken (so an uncontended call adds nothing to it), from the clock before the blocking `lock` to the clock after it.
- **The lane pass is split into its wait and its hold**: `OwnStack::pump_timed(began)` takes the `Instant` that the lane loop already reads for the pass. A free lock is taken at once, so `began` stands for the moment of the acquisition and the call reads no clock of its own; a taken lock is timed from `began`. A pass that moved something is timed as a hold with one more clock read at the release. A pass that moved nothing is counted (`calls`) and not timed (`holds` is smaller than `calls`), because 96% of the 9 million passes a second move nothing and hold the lock for well under a microsecond. `LoopStats::busy_ns` adds the time of the busy passes, so a pass is wait plus hold plus the rest, which the agent can print as the difference.
- **Per-second maxima**: `OwnStack::take_lock_maxima()` (the longest wait and the longest hold of each kind since the last call, reset by the call), `LoopCounters::take_pass_max_second()`, and `Monitor::lock_maxima()` (both, for each lane: `LaneSecond`). One reader calls them once a second, which is the agent's `stack_second`. The since-start maxima (`lock_wait_max_ns`, `pass_max_us`) stay, so nothing that reads them changes.
- Where the figures live: plain integers inside the stack, updated by the holder under the lock (no atomic and no shared cache line beyond the lock's own). The cost is one clock read per call of the non-pass kinds at the acquisition and one at the release, and one at the release for a lane pass that moved something. The number of calls per session is not measured yet (the new `calls` counters give it). If it is a few tens, 90,000 sessions a second make a few million calls with two clock reads each, which at 20 to 25 ns a read is a few tenths of a vCPU. That is an estimate and a cost to measure: step 4 of the host test compares the lane CPU of the head with the commit of change 1.
- Tests (no root): `a_wait_and_a_hold_are_charged_to_their_callers` (a thread holds the lock as `Session` for 300 ms while another reads `stats()`, 300 ms and not 30 so that a loaded machine does not eat the margin of the 20 ms asserts: the monitor has one contended call and a wait of 20 ms or more, the session one hold of 20 ms or more in the last histogram bucket and no wait, and the maxima of the second reset when read while the totals keep them), `the_callers_of_a_handshake_are_counted_apart` (accept and connect are counted apart, an empty pass counts a call and no hold, and `local_addr()` and `peer_addr()` add no call of any kind), `lockstat::tests` (the bucket edges and the reset of the maxima), `loopstat::tests::the_longest_pass_of_a_second_starts_again_when_read`, and `engine/fps-datapath/tests/lock_figures.rs` (a lane of memory ports: the maxima of the first read are set, those of the next read are not those of the first, the calls are counted by kind, and wait plus hold of the pass do not exceed the busy time). These tests do not fail before the change in the sense of an assertion: they use calls that did not exist, so they do not compile before it. What fails before is the absence of the figures.

### Shared page notes: the exact additions for `engine/fps-agent/src/run.rs`, `fn stack_second` (do not edit in this PR; the coordinator applies them)

This diff compiled against this branch (`cargo check -p fps-agent --tests`), the existing tests of `engine/fps-agent/tests/stack_second.rs` ran with it applied, and it was reverted. It adds to the `stack second` line 7 + 2 fields for the all-lane view, the 16 buckets of the pass hold, and one `stack lock lane N second T` line for each lane (joined to the first line by a newline, so the caller `writeln!(log, "{}", stack_second(...))` does not change). The lane lines do not match the `stack second` pattern of `first_mover.py` (they read `stack lock lane`). `m.lock_maxima()` resets the maxima, so `stack_second` must be its only caller.

Fields of the `stack second` line (totals since the start over all lanes unless it says second; a rate is the change between two lines):

| Field | Meaning |
|---|---|
| `pass_max_second_us` | longest busy pass of any lane in the second (replaces `pass_max_us`, which stays) |
| `lane_busy_ns` | time of all busy passes of all lanes |
| `lk_<kind>_calls`, `_contended`, `_wait_ns`, `_holds`, `_hold_ns` | for `<kind>` in `pass`, `accept`, `connect`, `session`, `monitor` |
| `lk_<kind>_wait_max_ns`, `lk_<kind>_hold_max_ns` | the longest of any lane in the second (replaces `lock_wait_max_ns`, which stays) |
| `lk_pass_hold_b0` to `lk_pass_hold_b15` | the pass hold histogram summed over lanes |

The `stack lock lane N` line has the same fields for one lane, so the wait of the hub at lane N is `lk_accept_wait_ns` and the hold of its passes is `lk_pass_hold_ns`.

```diff
diff --git a/engine/fps-agent/src/run.rs b/engine/fps-agent/src/run.rs
index d422dd4a..221cb000 100644
--- a/engine/fps-agent/src/run.rs
+++ b/engine/fps-agent/src/run.rs
@@ -1245,6 +1245,49 @@ fn stack_second(
             .max()
             .unwrap_or(0),
     );
+    // TRN-41: the lock of each stack by caller. The counts, waits, and holds
+    // are totals since the start over all lanes; the two maxima of each caller
+    // and the longest pass are those of the second (`Monitor::lock_maxima`
+    // resets them, so this is its only caller).
+    let second = m.lock_maxima();
+    put(
+        "pass_max_second_us",
+        second.iter().map(|l| l.pass_max_us).max().unwrap_or(0),
+    );
+    put("lane_busy_ns", sum(&|s| s.lane_loop.busy_ns));
+    for c in fps_datapath::LOCK_CALLER_ALL {
+        let n = c.name();
+        let by = |f: &dyn Fn(&fps_datapath::LockStats) -> u64| {
+            stats.iter().map(|s| f(s.stack.locks.of(c))).sum::<u64>()
+        };
+        put(&format!("lk_{n}_calls"), by(&|k| k.calls));
+        put(&format!("lk_{n}_contended"), by(&|k| k.contended));
+        put(&format!("lk_{n}_wait_ns"), by(&|k| k.wait_ns));
+        put(&format!("lk_{n}_holds"), by(&|k| k.holds));
+        put(&format!("lk_{n}_hold_ns"), by(&|k| k.hold_ns));
+        put(
+            &format!("lk_{n}_wait_max_ns"),
+            second
+                .iter()
+                .map(|l| l.locks[c as usize].wait_ns)
+                .max()
+                .unwrap_or(0),
+        );
+        put(
+            &format!("lk_{n}_hold_max_ns"),
+            second
+                .iter()
+                .map(|l| l.locks[c as usize].hold_ns)
+                .max()
+                .unwrap_or(0),
+        );
+    }
+    for b in 0..fps_datapath::HOLD_BUCKETS {
+        put(
+            &format!("lk_pass_hold_b{b}"),
+            sum(&|s| s.stack.locks.of(fps_datapath::LockCaller::Pass).hold_hist[b]),
+        );
+    }
     put(
         "handoff_dropped",
         sum(&|s| s.handoff_client.handoff_dropped + s.handoff_server.handoff_dropped),
@@ -1288,6 +1331,38 @@ fn stack_second(
         }
     }
     put("rss_kib", rss_kib().unwrap_or(0));
+    // TRN-41: one `stack lock` line a lane, so that the wait of the hub at
+    // each lane and the hold of each lane's pass are figures. The fields are
+    // the same as above, for one lane. The line is joined to the `stack
+    // second` line with a newline, and the parsers of `stack second` skip it.
+    for (i, (s, l)) in stats.iter().zip(&second).enumerate() {
+        let _ = write!(
+            line,
+            "\nfps-agent: stack lock lane {i} second {:.3} pass_max_second_us {} lane_busy_ns {}",
+            elapsed.as_secs_f64(),
+            l.pass_max_us,
+            s.lane_loop.busy_ns
+        );
+        for c in fps_datapath::LOCK_CALLER_ALL {
+            let (n, k, mx) = (c.name(), s.stack.locks.of(c), &l.locks[c as usize]);
+            let _ = write!(
+                line,
+                " lk_{n}_calls {} lk_{n}_contended {} lk_{n}_wait_ns {} lk_{n}_holds {} \
+                 lk_{n}_hold_ns {} lk_{n}_wait_max_ns {} lk_{n}_hold_max_ns {}",
+                k.calls, k.contended, k.wait_ns, k.holds, k.hold_ns, mx.wait_ns, mx.hold_ns
+            );
+        }
+        for (b, v) in s
+            .stack
+            .locks
+            .of(fps_datapath::LockCaller::Pass)
+            .hold_hist
+            .iter()
+            .enumerate()
+        {
+            let _ = write!(line, " lk_pass_hold_b{b} {v}");
+        }
+    }
     line
 }
 
```

How to read the figures once they exist (the three questions of the decision log):

1. **Does the hub wait for the long passes of all lanes in turn?** `lk_accept_wait_ns` per lane against `lk_pass_hold_ns` per lane, and `lk_accept_wait_max_ns` against `lk_pass_hold_max_ns` in the same second. If the hub's wait at a lane is mostly in seconds where that lane's pass hold maximum is large, the hub waits for passes. A hub runtime per lane gets a package only if this holds for all lanes in turn.
2. **Is a long pass a holder that lost its CPU or work under the lock?** `pass_max_second_us` against `lk_pass_hold_max_ns` (the pass time minus the hold is the wait and the rest), and the histogram: a hold that exceeds 1 ms with the lane's `lane_runq_wait_ns` rising in that second is a holder off its CPU; a hold of the same length with a flat run queue wait is work (the `sendto`).
3. **Who else holds it?** `lk_session_hold_ns` and `lk_monitor_hold_ns` against `lk_pass_hold_ns`: the share of the hold that the passes own.

## Acceptance status

This table is from rounds 2 and 3. From 2026-12-13 the open items are the closing conditions of 2026-12-13 in the plan (TRN-41 acceptance, the item that starts "Closing conditions of 2026-12-13"), and the cause item restated that day.

| # | Item | Status | Evidence and what is open |
|---|---|---|---|
| 1 | The results hold the timeline and the cause; the test without root fails before the change and passes after it | **Open** | The timeline is in (round 1 and `event-r3.txt`). The cause is named as far as the data goes (section 4) and not to a part: the first stall is not identified. No change was made, so no test can fail before and pass after. The tests that exist pass before and after |
| 2 | 120 s three times at the highest level that passes in three of three ladders; each run passes by the bar, no signal, no guard refusal, `handoff_dropped` 0, kernel counters in the results | **Not met at f52d1fe2** (vetting agent, 2026-11-29): repeat 3 passed the bar with an overload event in it, and the item now requires no overload event | 90,000 passed 3 of 3 ladders of 10 s (88,575 to 90,079), 94,868 failed once (the refine level) and 100,000 failed in all 3, so 90,000 is the highest level that passes in 3 of 3 and the next tested level is 5.4% above it. The three runs of 120 s pass (0, 0 and 4,462 of 11,028,574 failed, bar 0.1%), exit 0, refused 0, `handoff_dropped` 0, kernel counters in `summary.md` and the logs. But 1 of 4 runs here and the deciding run had the event, so the level is not sustained with margin: 2 falls in 5 runs of 120 s or more at this level |
| 3 | 600 s at that level passes and the live sides, the stack's connections by state, and the least available memory are flat over its second half | **Met** | 54,230,712 sessions, 0 failed, peak live 1,130, least available 14,737 MiB. The two quarters of the second half (stack lines 300 to 450 s and 450 to 600 s): client live max 852 and 787, server table 90,694 and 90,880, server timer heap 181,369 and 181,756, slots 93,288 and 93,337, RSS 491,236 and 492,480 KiB |
| 4 | Throughput, concurrency, and TLS rows of the AF_XDP arm not below the run of 2026-11-29 by more than 10%; `handoff_dropped` 0 at every level | **Not run** | The new runs are `session_rate` only. The counters add one clock read and one atomic add per busy pass, so a change is not expected, and it is not measured |
| 5 | The level that each backend holds for 120 s on the same commit in one session, and the ratio | **Not run (coordinator)** | The kernel arm held 100,000 for 120 s on 2026-11-29 (a different commit). At 90,000 against 100,000 the ratio is 0.90 and it rests on a level that fell in 2 of 5 runs of 120 s. It needs both backends on one commit in one session, and the AF_XDP level should be the one that holds in every run of that session |

### Round 3 on the guest (2026-11-30, `guest-2026-11-30-r3/`)

| Item | Result |
|---|---|
| Runs | change 1 alone: 3 x 120 s at 90,000 and 60 s at 100,000; the same with spin 32 (diagnostic); the head with the lock figures, with no flag and with spin 32, one run of 120 s each. All passed with 0 failed (11,028,574 sessions at 90,000, 6,253,449 at 100,000), refused 0 |
| Acceptance 2 (level for 120 s) | Still not met with margin: repeat 3 of change 1 had a pass of 17.7 ms, a hub lag of 23.7 ms and a server accept queue of 314, and passed. 100,000 passed once for 60 s, which decides nothing |
| Change 1 against AGT-32 (two sessions) | `lock_contended` 335k to 366k against 369k to 382k (about 8% lower); lane CPU, hub busy and hub run queue wait did not rise. Lock wait (4.7 to 4.9 against 6.3 to 7.0 s/s), lane run queue wait (1.45 to 1.48 against 1.62 to 1.72 s) and passes (9.0M to 9.2M against 7.9M to 8.2M) moved the other way with no flag, while the spin 32 pair is flat (lock wait +2%): the README reads these as drift between the sessions, not as change 1 |
| Cost of the counters | Lane CPU 5.59 vCPU against 5.72 to 5.81: none measurable. Passes fell 7 to 11% and `lock_contended` 8 to 16% against change 1, one run each |
| Who holds the lock | The lane passes hold each stack about 0.44 s of every second (3.48 s summed over 8 stacks); the other callers together hold about 0.02 s per stack. Per contended call the wait is 7.6 us (pass), 15.2 us (accept), 35.1 us (connect), 33.6 us (session). Most of the wait of the hub is the ordinary passes: the longest accept wait of a second is 2.9 ms against 0.70 s of accept wait, and spin 32 removes the long passes (longest pass hold 1.9 ms against 4.9 ms) and not the wait |
| Open | Which holder stalls first in an event, the per-thread series of an event, and both backends on one commit |

## Round 4, change 2 of the decision of 2026-11-30: a pass sends without the stack lock

Only this change is in this round (the receive outside the lock, and the empty pass without a lock, are the next one). Two commits on `wp/TRN-41-r4`, so the coordinator can A/B the change against its parent `13a872c9`:

| Commit | What | Behavior |
|---|---|---|
| `df5229d4` | the change and its test | changes |
| `a0f7c94c` | the send figures (`OwnStats::send`, `take_send_max_ns`, `LaneSecond::send_max_ns`) | none |

Parent against change: `13a872c9` against `df5229d4`. The counters are not in `df5229d4`, so the A/B costs no extra clock read. The agent lines that print the counters (below) come with `a0f7c94c`, which is the head to run for the figures.

### The change

- `engine/fps-tcp-own/src/lib.rs`. The links leave `Inner` for a second mutex, `Shared::links` (`LinkLane`: the two links, and the frames that wait for each). Only the pumping thread takes it. `OwnStack::pumper()` returns a `Pumper` that holds it, and the lane thread of `engine/fps-datapath/src/lib.rs` (`run_lane`) takes it once and passes with it, so a pass costs no second lock. `OwnStack::pump()` and `pump_timed()` take it for one call (tests), and `drive()` takes it for each batch. Do not call them from a thread while a lane thread pumps the same stack: they wait for the lane thread for good.
- A pass is a loop of batches, as before. Under the stack lock (`Inner::gather`) a batch receives from both links, fires timers, builds the frames of the dirty connections, and hands each host's `out.queue` to the lane (a swap when the lane's queue is empty, an append behind unsent frames otherwise, so the order holds). The stack lock is then released, and `LinkLane::send` runs `send_batch` and the flush (the copy mode `sendto` and its kick) with it free. The next batch takes the lock again, so the lock is released between the batches of a pass. A batch ends the pass when it built, received and sent nothing.
- A frame that the link refuses (`Err`) is dropped as before, and counted in `bad_frames` of the host under a short lock after the send (rare path). A link that takes none (`Ok(0)`) keeps its frames in the lane and the next pass retries them; `drive()` sleeps 50 us in that case as before (`Pumped::blocked`).
- What changes in the figures. A busy pass takes the stack lock once for each batch, so `lk_pass_calls` and `lk_pass_holds` rise (a busy pass has at least one more call than before, the one that finds nothing, which is counted and not timed), and the hold of a pass is the sum of its holds of batches and no longer includes the send. The contended and the wait figures of the other callers are the ones to compare. `HostSizes::out_queue` reads the host's own queue, which is empty after every batch; frames that wait for the link are in the lane and are not counted there.
- The memory of the lane: the handed queues swap with the lane's, so no frame is copied or allocated for the hand over; the copy into the queue memory of the link is as before.

### Test without root (fails before, passes after)

`engine/fps-tcp-own/tests/send_outside_lock.rs`, two tests: a link whose `send_batch_with` blocks at a gate (`a_send_that_blocks_does_not_hold_the_stack_lock`), and one whose `flush` does (`a_kick_that_blocks_does_not_hold_the_stack_lock`). A lane thread pumps, a connect gives the client a SYN, and while the send is stuck at the gate other threads call `stats()`, `counters()`, `state()`, and `listen()`. Each must return within 3 s. Then the gate opens and the handshake must finish (the frames that waited go out in order) and the send figures must be set (the counters commit). Checked on this machine: on `13a872c9`'s `lib.rs` both fail with "stats() waited for a send that blocks" after 12 s (`stats()`, `counters()`, `state()` and `listen()` all wait), and on the change both pass. The existing tests pass: `cargo test -p fps-tcp-own -p fps-datapath -p fps-backend-afxdp -p fps-udp-own` (memory port datapath tests, `tests/own.rs`, `tests/api.rs`, steady rate), and `cargo test -p fps-agent` except `session::an_unforced_agent_runs_http_smoke_on_the_kernel_backend_and_reports_it`, which fails in this sandbox on the kernel backend and uses no own stack (not run on the parent here; CI decides).

### The figures (`a0f7c94c`)

`OwnStats::send` (`SendStats`: `sends` that had frames to hand to the link, `frames`, `ns`, `max_ns`), kept in atomics that only the lane thread writes (a send is timed with two clock reads, only for a send that has frames), `OwnStack::take_send_max_ns()` for the longest send of the second (one reader, once a second, like `take_lock_maxima`), and `LaneSecond::send_max_ns`. `send_ns` is the time outside the lock, next to `lk_pass_hold_ns`.

### Shared page notes: the exact additions to `fn stack_second` in `engine/fps-agent/src/run.rs` (do not edit in this PR; the coordinator applies them)

It compiled (`cargo check -p fps-agent --tests`), `cargo test -p fps-agent --test stack_second` passed with it applied (4 tests), and it was reverted. New fields: `send_calls`, `send_frames`, `send_ns` (totals since the start over all lanes), `send_max_ns` (the longest send of any lane in the second), and the same four for one lane on each `stack lock lane N` line. `send_ns` per second is the seconds of the sends outside the lock, to read against `lk_pass_hold_ns`.

```diff
diff --git a/engine/fps-agent/src/run.rs b/engine/fps-agent/src/run.rs
index 221cb000..08870ce7 100644
--- a/engine/fps-agent/src/run.rs
+++ b/engine/fps-agent/src/run.rs
@@ -1255,6 +1255,14 @@ fn stack_second(
         second.iter().map(|l| l.pass_max_us).max().unwrap_or(0),
     );
     put("lane_busy_ns", sum(&|s| s.lane_loop.busy_ns));
+    // TRN-41 round 4: the send outside the lock, next to the hold.
+    put("send_calls", sum(&|s| s.stack.send.sends));
+    put("send_frames", sum(&|s| s.stack.send.frames));
+    put("send_ns", sum(&|s| s.stack.send.ns));
+    put(
+        "send_max_ns",
+        second.iter().map(|l| l.send_max_ns).max().unwrap_or(0),
+    );
     for c in fps_datapath::LOCK_CALLER_ALL {
         let n = c.name();
         let by = |f: &dyn Fn(&fps_datapath::LockStats) -> u64| {
@@ -1338,10 +1346,15 @@ fn stack_second(
     for (i, (s, l)) in stats.iter().zip(&second).enumerate() {
         let _ = write!(
             line,
-            "\nfps-agent: stack lock lane {i} second {:.3} pass_max_second_us {} lane_busy_ns {}",
+            "\nfps-agent: stack lock lane {i} second {:.3} pass_max_second_us {} lane_busy_ns {} \
+             send_calls {} send_frames {} send_ns {} send_max_ns {}",
             elapsed.as_secs_f64(),
             l.pass_max_us,
-            s.lane_loop.busy_ns
+            s.lane_loop.busy_ns,
+            s.stack.send.sends,
+            s.stack.send.frames,
+            s.stack.send.ns,
+            l.send_max_ns
         );
         for c in fps_datapath::LOCK_CALLER_ALL {
             let (n, k, mx) = (c.name(), s.stack.locks.of(c), &l.locks[c as usize]);
```

### Host test, round 4 change 2

Where: the guest fps-qa06 as root (`bench/qa06/run.sh` calls `sudo -n`), one session, no agent flag. Parent and change in two worktrees, so a build does not replace the other. The agent diff above (which the coordinator applies) is needed for the send figures and only for them; the A/B itself reads the existing `lk_*` lines. Build timeout 1800 s each:

```
git worktree add ~/w-trn41-p 13a872c9
git worktree add ~/w-trn41-c df5229d4
cargo build --release -p fps-agent --manifest-path ~/w-trn41-p/Cargo.toml --target-dir ~/tgt-trn41-p
cargo build --release -p fps-agent --manifest-path ~/w-trn41-c/Cargo.toml --target-dir ~/tgt-trn41-c
```

Keep worktrees and build targets on the guest's disk: `/tmp` on fps-qa06 is a RAM tmpfs of 7.9 GB, and a shutdown loses it (the first A/B of this change was lost that way). The A/B ran on 2026-12-12 with targets in `~/tgt-r4b` and `~/tgt-r4c` (`results/trn41/guest-2026-12-12-r4/run.sh`).

(The parent has the lock figures of round 3, so it prints the same lines. For the `send_*` fields build the head `a0f7c94c` with the agent diff and run it as a third arm.)

Three alternating pairs of 120 s at 90,000, no flag, parent first (each about 2.5 minutes, timeout 450 s each, 18 minutes in all):

```
bench/qa06/run.sh /tmp/trn41-r4-p1 --agent /tmp/trn41-p/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-r4-c1 --agent /tmp/trn41-c/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-r4-p2 --agent /tmp/trn41-p/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-r4-c2 --agent /tmp/trn41-c/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-r4-p3 --agent /tmp/trn41-p/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-r4-c3 --agent /tmp/trn41-c/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
```

Then three runs of 60 s at 100,000 with the change (about 1.5 minutes each, timeout 300 s each):

```
bench/qa06/run.sh /tmp/trn41-r4-c100k-1 --agent /tmp/trn41-c/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-r4-c100k-2 --agent /tmp/trn41-c/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-r4-c100k-3 --agent /tmp/trn41-c/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0
```

Return a `tar czf` of each directory. Compare per second over seconds 20 to 115, pair by pair (parent against change of the same pair): the expected effect (vetting agent) is `lk_pass_hold_ns` 3.48 to 2.8 to 3.0 s/s, the app waits (accept, connect, session) 5.87 to 4.0 to 4.7 s/s, hub busy 0.85 to 0.70 to 0.75, lane CPU within 2%. Read `lk_pass_calls` and `lk_pass_holds` knowing that they rise by design (above). If the app waits do not fall by a quarter, the send was not what the others waited for. Pass: verdict `pass`, `refused` 0, `handoff_dropped` 0, no signal exit, no overload event.

## Round 4, step 1: first event times

Step 1 of the order of 2026-12-13 (`2026-12-13T0730-decision-trn-41-change-3-held-round-4-order.md`): one commit with no change of behavior, then 18 runs of 60 s at 100,000 at that head. Branch `wp/TRN-41-fe`, from `66db97fa` (main with change 2, #793; change 3 is not in it).

| Commit | What | Behavior |
|---|---|---|
| the TRN commit | `engine/fps-tcp-own` (`lockstat.rs`, `host.rs`, `lib.rs`) and `engine/fps-datapath/src/loopstat.rs`: the first event times | none |
| the agent commit | `fn stack_second`, `HubStats` in `engine/fps-agent/src/transport.rs`, `tests/stack_second.rs`, `docs/wiki/Agent.md` (outside workstream TRN, allowed by the coordinator in this PR) | none |
| the host test commit | `results/trn41/steal.sh`, this section, the log entry, the Transport paragraph | none |

### What is recorded

All times are microseconds of `CLOCK_MONOTONIC`, 0 means never, each is set once and never moves, so the eight stacks and the hub compare.

| Figure | Where | Line |
|---|---|---|
| first busy pass above 2 ms | `LoopCounters::first_pass_us`, set in `busy_pass` | `first_pass_us` on `stack lock lane N` |
| first hold of a pass above 2 ms | `LockLedger::held` (caller `Pass`, under the lock) | `first_pass_hold_us` |
| first wait above 2 ms of each caller | `LockLedger::acquired` | `first_wait_pass_us`, `_accept_`, `_connect_`, `_session_`, `_monitor_` |
| first accept queue above 256 | `HostCounters::first_accept_queue_us` of the server host, after a push to a listener's queue (that listener's queue, not the sum over listeners) | `first_accept_queue_us` |
| hub first timer delay above 5 ms | `HubStats::lag` in `measure_lag` | `hub_first_lag_us` on `stack second` |
| lane thread CPU, run queue wait, slices | the existing `LoopStats::thread` (`/proc/thread-self/schedstat`, every 4,096 passes), now per lane | `lane_cpu_ns`, `lane_runq_wait_ns`, `lane_slices` on `stack lock lane N` |

The clock: `fps_tcp_own::monotonic_us()`. The crate forbids `unsafe`, and std does not give the value of an `Instant`, so the first call reads it from the `Debug` form of `Instant` on Linux (`tv_sec`, `tv_nsec`), or `/proc/uptime` where that has another shape, and later calls add the time of `Instant`. It is called only when a first event happens. A first event costs one extra check on the path that already measured the hold, the wait, or the pass; the hold and wait fields sit in the lock ledger under the lock, the lane's first pass is a relaxed atomic compare-exchange.

### Tests without root (fail before, pass after; before the change they do not compile, the fields do not exist)

- `fps-tcp-own` `lockstat::tests::a_first_event_time_is_set_once`, `tests::the_first_long_pass_hold_is_noted_once` (a sleeping holder of 5 ms sets the time, a 0.2 ms hold, a long hold of another caller do not, later holds do not move it), `tests::the_first_long_wait_is_noted_for_its_caller`, `tests::an_accept_queue_above_256_notes_its_time` (256 queued connections note nothing, the 257th does, once), `lockstat::tests::the_monotonic_clock_is_nonzero_and_does_not_go_back`.
- `fps-datapath` `loopstat::tests::the_first_pass_above_2_ms_is_noted_once`.
- `fps-agent` `transport::tests::the_first_hub_timer_delay_above_5_ms_is_noted_once`, `a_task_that_blocks_the_hub_thread_sets_the_first_delay`; `tests/stack_second.rs` checks the new keys on the lane line and `hub_first_lag_us` on the stack second line. `tests/host/first_mover.py` reads generic key value pairs of `stack second` lines and ignores the lane lines, so it needs no change.

### Host test, round 4 step 1: 18 runs of 60 s at 100,000 at this head

Where: the guest fps-qa06 (`bench/qa06/run.sh` calls `sudo -n`). Keep the checkout and the build target on the guest's disk, never `/tmp` (a RAM tmpfs).

```
git worktree add ~/w-trn41-s1 <head of the PR>
cargo build --release -p fps-agent --manifest-path ~/w-trn41-s1/Cargo.toml --target-dir ~/tgt-trn41-s1
```

Build timeout 1800 s. Steal time: `bench/qa06/run.sh` reports the steal of a run as one figure (`/proc/stat` before and after), which cannot place a long event in a second. `engine/fps-datapath/results/trn41/steal.sh` reads `/proc/stat` and `/proc/uptime` once a second without root and writes a TSV (all vCPUs and each vCPU, with the uptime in microseconds so a second matches the first event times). Start it in a second shell, then the run; 18 runs of 60 s with the warm up and the pauses take about 35 minutes, so give the sampler 3000 s (timeout 3100 s):

```
engine/fps-datapath/results/trn41/steal.sh ~/trn41-s1/steal.tsv 3000
bench/qa06/run.sh ~/trn41-s1/run --agent ~/tgt-trn41-s1/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 18 --max-extensions 0
```

The second command needs sudo inside (it calls it itself), timeout 3600 s. Return `tar czf` of `~/trn41-s1` (the agent logs `af_xdp/session_rate-100000.rN.both.log`, the plans, `*.jsonl.gz`, the `fps-bench/v1` documents, `steal.tsv`). Pass: no `refused` in the guard line, `handoff_dropped` 0, no signal exit; a fall is a result.

What the coordinator reads: per run, the `first_*` and `hub_first_lag_us` of the last `stack lock lane` and `stack second` lines (they never move once set), ordered on the clock (the same `CLOCK_MONOTONIC`; the line's `second` field is the time since the start of the run, and the agent start on the same clock is the first event time minus the line's second at which it first showed). The question each fall answers is which event came first (a long pass, a long hold, a long wait of which caller, an accept queue above 256, or a hub delay), whether steal rose in that second (`steal.tsv`: `steal` jiffies, 100 a second per vCPU), and whether the lane thread of that stack waited for a CPU (`lane_runq_wait_ns`). The 18 runs count against the bar of the earlier note: 18 runs at 100,000 without a fall before a change is said to remove one.

### Measured

The 18 runs ran on 2026-12-13 (`engine/fps-datapath/results/trn41/guest-2026-12-13-s1/`): no fall, 0 failed, steal at most 8 jiffies a second. Every run spent its first event times in normal running (the times latch once a run), so the follow-up resets them each second with new thresholds (vetting of 2026-12-13). Not measured: the figures of the lane thread in a fall, and the cost of the counters (expected to be a clock read only at a first event).

### Round 4, step 2: spin_passes 64 (amended 2026-12-13)

**Amendment by the coordinator (2026-12-13, after the vetting of the first A/B).** The first A/B (32 against 256, `engine/fps-datapath/results/trn41/guest-2026-12-13-s2/`) tripped the rule: the client p50 was 7.5 to 8.4% above 256 in all three pairs at 90,000 and the hub was busy 0.66 to 0.67, while the client p99 was 40% lower. The vetting held 32 and set a flag sweep of 256, 128, 64 and 32 at a77f02e4 (one session, three rounds at 90,000 and two at 45,000) with a pick rule fixed in advance: the smaller of 64 and 128 whose client p50 is not above the no-flag run by more than 5% in two of three rounds at 90,000 and both at 45,000, whose client p99 is lower by at least 10% in two of three rounds at 90,000, with the completed rate not lower by more than 3% and 0 failed; 32 must reproduce the first A/B. The sweep (2026-12-13, `engine/fps-datapath/results/trn41/guest-2026-12-13-sweep/`): 32 reproduced it; 64 had client p50 421 to 424 against 445 to 456 at 90,000 and 314 against 316 to 319 at 45,000, client p99 1605 to 1628 against 2524 to 3170, 0 failed, hub 0.63 to 0.64; 128 also qualified (p50 406 to 410, p99 1900 to 1921, hub 0.57 to 0.58). The rule takes the smaller, so the default is 64, and the step 2 A/B runs again as written, with three pairs of 60 s at 45,000 under the same bars. The hub clause (below 0.60 at 90,000) is expected to return it to the vetting agent.

The host test script now goes on after a run that does not pass the runner's bar (a fall is a result; noted in `failed-runs.txt`), keeps the steal sampler until it ends, and runs the 45,000 pairs. The pairs are twelve runs at 90,000 and 100,000 and six at 45,000.


The change: `DatapathConfig::default().spin_passes` is 64 (it was 256; 32 in the first version of this PR, `9c0bfd95`). The agent tests that pinned 256 and the `stack settings` line of `Agent.md` follow in a second, coordinator style commit: with no flag the line reads `lane_spin_passes 64 lane_idle_sleep_us 30 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0`. Tests that used 32 as a flag value to differ from the default use 64 now. Not measured yet: the runs below.

Tests without root: `fps-datapath` `tests/spin_default.rs` (memory ports). `the_default_is_64_spin_passes` and `an_idle_lane_sleeps_after_the_default_spin` fail at 256 and at 32 (an idle lane spins exactly `spin_passes` passes and has no busy pass) and pass at 64. The second runs an idle lane until it slept 50 times and reads the loop stats after `stop`: the passes spun are `passes - busy_passes - sleeps`, which is 32 for each run of empty passes. `a_set_spin_is_the_number_of_passes_before_the_sleep` shows that a set value (7) is the number of passes before the sleep.

#### Host test, round 4 step 2

Where: the guest fps-qa06, one session for both arms, no agent flag on either arm (so the settings line of both reads `diagnostic 0`), `steal.sh` running for the whole session. `engine/fps-datapath/results/trn41/ab_spin.sh` does the sequence as one argv and starts and stops `steal.sh` itself. Build targets on the guest disk, never `/tmp`:

```
git worktree add ~/w-trn41-s2-parent <head of origin/main>
git worktree add ~/w-trn41-s2-head <head of the PR>
cargo build --release -p fps-agent --manifest-path ~/w-trn41-s2-parent/Cargo.toml --target-dir ~/tgt-trn41-s2-parent
cargo build --release -p fps-agent --manifest-path ~/w-trn41-s2-head/Cargo.toml --target-dir ~/tgt-trn41-s2-head
```

The parent is the head of `origin/main` (the formal A/B of 64 used `d0934edd`: change 2, step 1 and the first event times per second; the first A/B of 32 used `a77f02e4`). Build timeout 1800 s each. The head differs from the parent in the constant, the tests and the docs.

```
engine/fps-datapath/results/trn41/ab_spin.sh pairs ~/tgt-trn41-s2-parent/release/fps-agent ~/tgt-trn41-s2-head/release/fps-agent ~/trn41-s2/pairs
```

Needs sudo inside (run.sh calls it), timeout 7200 s (18 runs: twelve at 90,000 and 100,000 and six at 45,000, of 60 or 120 s with the warm ups, about 1 hour 30 minutes; the sampler runs until the script ends). It runs three pairs of 120 s at 90,000, three pairs of 60 s at 100,000 and three pairs of 60 s at 45,000, in the order 90k pair 1, 100k pair 1, 90k pair 2, 100k pair 2, 90k pair 3, 100k pair 3. The arms alternate: pairs 1 and 3 run the parent first, pair 2 the head first. Every run has `--max-extensions 0` (the plan names it for the ladder only; here it keeps each run at its stated length).

Then the winner (by the rule below) gets the ladder:

```
engine/fps-datapath/results/trn41/ab_spin.sh ladder <agent of the winner> ~/trn41-s2/ladder
```

3 runs of 60 s at each of 105,000, 110,000, 115,000 and 120,000 with `--max-extensions 0`, timeout 4000 s (the sampler runs until the script ends). Return `tar czf` of `~/trn41-s2` (logs, plans, `*.jsonl.gz`, documents, `steal.tsv` of each stage).

Decision rule (`plan/work-packages.yaml`, TRN-41, written for 32 and applied to 64 after the sweep): the new value becomes the default when the client median and 99th percentile are not above 256 by more than 5% in two of three pairs, the completed rate is not lower by more than 3%, no run at 100,000 falls, and the hub stays below 0.60 s a second at 90,000 in all three pairs. When the sessions are better but the hub is at 0.60 or above, it returns to the vetting agent. Otherwise 256 stays (this pull request is not merged) and step 3 runs against main. The hold bar does not apply to this step. The first level of the ladder where two of three runs fall gives the overload of the cause item.

Pass of each run: no `refused` in the guard line, `handoff_dropped` 0, no signal exit. A fall is a result.

#### Measured (2026-12-13; raw files committed)

`engine/fps-datapath/results/trn41/guest-2026-12-13-s2/README.md` has the four sessions of the day: the first A/B (32 against 256 at `a77f02e4`), the two ladders (256 and 32, 105,000 to 120,000), the flag sweep (256, 128, 64 and 32 at `a77f02e4`) and the formal A/B (64 against 256 at `d0934edd`). In the formal A/B the client p50 at 64 was 6 to 7% lower at 90,000, 17% lower at 100,000 and 1 to 4% lower at 45,000, the client p99 15 to 64% lower, the completed rate equal and nothing fell; the hub was 0.64 to 0.65 against 0.61 to 0.62 at 90,000. The vetting of 2026-12-13 merges 64: every session clause passes, and the hub clause does not separate the arms (main is at 0.61 to 0.62 itself); the hub trigger of the summary is read on the step 3 session. The server-side median rose at 90,000 (238 to 240 against 216 to 219 µs) and at 45,000 (174 to 175 against 147 to 152) and fell at 100,000 (253 to 254 against 262 to 267); see the README.

## Round 4: first event times per second

The follow-up to step 1 that the vetting of 2026-12-13 asked for (`2026-12-13T1000-decision-trn-41-step-1-read-step-2-spin-default.md`, and the deliverable "Vetting of 2026-12-13 after step 1 (#800)" in `plan/work-packages.yaml`). Branch `wp/TRN-41-fa`, from `9e11f867` (main with step 1, #800, and the plan, #801). No change of behavior, and no guest run of its own: the step 2 run reads the lines. Two commits: the TRN paths (with this section, the log entry, and the Transport paragraph), and the agent commit (`fn stack_second`, `HubStats`, `tests/stack_second.rs`, `docs/wiki/Agent.md`; outside workstream TRN). The TRN commit alone does not build `fps-agent`, which reads the fields that moved; the agent commit restores it, so the two go in one pull request.

| Item | Before (step 1) | Now |
|---|---|---|
| Reset | set once a run, never moved | taken and reset by the per-second reader, like the `lk_*_max_ns` maxima; 0 means none in that second |
| First busy pass | above 2 ms | above 16 ms (`FIRST_PASS_US`) |
| First hold of the lock by a pass | above 2 ms | above 4 ms (`FIRST_PASS_HOLD_US`) |
| First wait of each kind of caller | above 2 ms | above 2 ms, one constant for all kinds (`FIRST_WAIT_US`, `engine/fps-tcp-own/src/lockstat.rs`); the coordinator sets it later from the raw logs |
| Hub timer delay | above 5 ms | above 10 ms (`FIRST_LAG_US`) |
| Accept queue | above 256 at a host | above 256 in the queue of one listener (not the sum over listeners) |
| Clock | `Debug` form of `Instant`, then `/proc/uptime` | `clock_gettime(CLOCK_MONOTONIC)` in `fps_backend_afxdp::sys::monotonic_us`, re-exported as `fps_backend_afxdp::monotonic_us`; `fps_tcp_own::monotonic_us` calls it (the one module with `unsafe` that `fps-tcp-own` already depends on through the crate) |

### Where each time lives now

- The lock: `LockMax` (the per-second record of a kind of caller) has `first_wait_us` and `first_hold_us` next to `wait_ns` and `hold_ns`. `LockLedger::acquired` and `held` set them with `note_first` under the lock, and `take_second` (`OwnStack::take_lock_maxima`) takes them with the maxima. `LockBook::first` and `LockFirsts` are gone (they were the latched copy).
- The accept queue: `Host::first_accept_queue_us` is a private field and not a counter any more, because a counter is cumulative and this one resets. `OwnStack::take_first_accept_queue_us` takes the server host's.
- The lane's pass: `LoopCounters::take_first_pass_second` (a `swap(0)` of the atomic). `LoopStats::first_pass_us` is gone.
- `Monitor::lock_maxima` returns them in `LaneSecond` (`first_pass_us`, `first_accept_queue_us`, and the lock times inside `locks`). The hub: `HubStats::take` returns the first delay with the two maxima, so `HubFigures::first_lag_us` is that of the second.
- A reader that takes them takes them away from the next reader, as with the maxima: one reader, once a second (`fn stack_second`). The keys of the agent lines are the same as in step 1.

### Tests without root

- `fps-backend-afxdp` `sys::tests::the_monotonic_clock_is_in_microseconds_and_agrees_with_instant`: not 0, not going back, 20 ms of sleep is 20,000 to within the window of two `Instant` reads (the difference cannot exceed the window and is at least the sleep), so the unit is microseconds.
- Per-second reset: `lockstat::tests::the_first_event_times_reset_each_second` (an event of second 1 is reported by the read of second 1, not by the read of second 2, and a new event of the next second is reported), `loopstat::tests::the_first_long_pass_resets_each_second`, `transport::tests::the_first_hub_delay_resets_each_second`. `tests/stack_second.rs` requires the nonzero values of each first event key to rise from line to line, which a latched time would fail.
- Thresholds at their new values: `lockstat::tests::a_hold_above_4_ms_and_a_wait_above_2_ms_note_their_time` (given nanoseconds: 4.000 ms and 1.999 ms do not, 4.001 ms and 2.001 ms do, only a pass sets the hold time), `loopstat::tests::the_first_pass_above_16_ms_is_noted_once_in_a_second` (15.999 and 16.000 ms do not, 16.001 does), `transport::tests::the_first_hub_timer_delay_above_10_ms_is_noted_once_in_a_second` (9,999 and 10,000 us do not, 10,001 does), `tests::an_accept_queue_above_256_notes_its_time` (two listeners with 200 each is no event, 256 in one is none, the 257th is, and it resets when taken).
- The two assertions that depended on the scheduler are fixed. "a short hold" in `the_first_long_pass_hold_is_noted_once` (a 0.2 ms sleep could overshoot) is gone from the test of the real lock, which now asserts only what a sleep guarantees (a hold of at least 6 ms, a Session hold is not a pass, a second read finds 0 because the first took it); the edge of the threshold is tested on the ledger with given nanoseconds. "no delay yet" in `a_task_that_blocks_the_hub_thread_sets_the_first_delay` (a timer that was 10 ms late for any reason broke it) is gone; the test records the clock before the task starts and asserts that the block set a time not before it and a delay of at least 20 ms.

### Not measured

No run. The cost is that of step 1 (a clock read at a first event; the read is now a `clock_gettime`, which is a vDSO call) plus one `swap` of an atomic and one extra Monitor lock call (`take_first_accept_queue_us`) a second per lane.

## Round 4, change 3 (built, measured, not merged)

**Record only.** Change 3 (a lane pass receives without the stack lock, and an empty pass takes none) was built, measured on the guest on 2026-12-13, and not merged. The code, its tests, the `pass_free`, `recv_*` and `Wake` fields, and the `Agent.md` and `Testing.md` rows live on the branch `wp/TRN-41-c3b` (PR #804, head `6fdb1412`; PR #804 stays unmerged and the branch is kept) and on `wp/TRN-41-c3`. None of them is on main. Where the sections below name a field, a test or a line of `Agent.md`, it is the branch's. The one fix that applies to main is the bounded wait in `engine/fps-datapath/tests/dns_scenarios.rs`.

Figures: `engine/fps-datapath/results/trn41/guest-2026-12-13-c3/` (change 3 against change 2, at the wrong parent) and `guest-2026-12-13-st3/` (the step 3 session). Verdict: `docs/wiki/log/2026-12-13T2100-decision-trn-41-change-3-not-merged.md`.

### The step 3 session and the verdict

Session 2026-12-13 19:44 to 20:30 UTC on fps-qa06 (arms A main `81405bcf` at spin 64, B the head of #804 at 64, B128 = B with `lane-spin-passes 128`; 25 runs, 0 failed; figures in `guest-2026-12-13-st3/README.md`; raw files and `SHA256SUMS` committed). At 90,000, A had client p50 429 to 435 and p99 1682 to 1688 µs, B 482 to 485 and 1927 to 1991, B128 451 to 453 and 2330 to 2376. Both B and B128 trip the rule of the plan (#805). The vetting of 2026-12-13: change 3 does not merge in round 4 and no variant gets a session; the client p99 rises with the spin count in every run of change 3; main at 64 reproduces step 2's 64 arm within 1%, so the guest pause (15:39 to 19:39 UTC, host disk full) left no mark; 3b part 2 is void; the cache-line suspect closes with no layout change. The mechanism is not settled (leading inference: workers run through instead of blocking on the lock, client and server worker i share a vCPU, and a lane sleep costs about 80 to 90 µs with the default 50 µs timer slack). Bugs filed: #806 (`kick` on main tests `has_dirty` only, drive mode) and #807 (`datapath_run` flaky under load).

### Round 4, change 3 of the decision of 2026-11-30 (as built, PR #798 and then PR #804): a pass receives without the stack lock, and an empty pass takes none

Built on change 2 (`wp/TRN-41-r4`, 53b53d87, PR #793). Two commits for the code, so the coordinator can A/B the change alone against its parent `53b53d87`:

| Commit | What | Behavior |
|---|---|---|
| `3cf09167` | the change, its tests, the three tests that had to learn that an empty pass takes no lock | changes |
| `6eff3b42` | `OwnStats::pass_free`, the passes that took no lock | none |

Parent against change: `53b53d87` against `3cf09167`. The counter is not in `3cf09167`, so the A/B costs no extra store. The agent lines that print `pass_free` (below) come with the head, `6eff3b42`.

#### The change

- `engine/fps-tcp-own/src/lib.rs`. A pass is a loop of batches, as in change 2, and a batch is now: (1) the lane takes the frames of both links with no lock of the stack (`LinkLane::receive`: up to 16 batches of 64 frames of each link). The link is the splitter in the datapath, so the hooks (ARP and ND answers, DHCP, UDP), the neighbor cache, and the hand over of frames of other lanes run here. The splitter calls back only for frames of the hosts of this lane, and the callback copies each into a buffer of the lane (`RxBuf`, one `Vec<u8>` and the end of each frame, grown once and reused: no allocation per frame once warm). (2) It takes the stack lock only if the buffer holds a frame, or a call left work, or a timer is due, and then (`Inner::gather`) gives the frames to the hosts, fires timers, builds frames, and hands each host's queue to the lane. (3) It sends with the lock released, as in change 2. A pass for which (2) is false takes no lock and reads at most one clock (see below).
- What "a call left work" and "a timer is due" read. `Shared::wake` (`Wake`) holds two atomics, `work` (dirty connections, or frames in the queue of a host) and `deadline` (the earlier of the two hosts' timer heaps, which may be stale). Every holder of the stack lock writes them in `Held::drop`, before the guard is released (`Inner::publish`, one load and a store only when the value changed), so they are those of the last unlock. That includes `drop_app`, which arms the FIN_WAIT_2 timer and marks nothing dirty, and the resets that `abort` and `unlisten` queue at once: they are why `work` also looks at the queue of each host and not only at the dirty list. A stale head of the heap makes one pass take the lock and pop it; it cannot loop, because `expire` pops every timer that is due. The pass reads the clock for the deadline only when a timer is armed (`Wake::needs_pass`).
- `Pumped::deadline` (the sleep of `drive()`) comes from the same cache.
- `OwnStats::pump_passes` counts the batches that took the lock, as it did, so it falls with the empty passes. `LockCaller::Pass` `calls` are the batches that took the lock. An empty pass is no call and no hold.
- A diagnostic that read the clock at every receive. `SlowStartDiag::max_receive_gap_us` (the interop harness reads it, nothing in the stack does) was the largest gap between two `receive` readings of a host while a slow start ran. A host cannot read the clock for a pass that does not lock it, and measuring it only at the batches that lock gave 800,011 us against 3,216 us at the parent in the interop row "kernel receiver stops reading" (the gaps between frames, not between looks). The lane now measures the gap between its looks at the links from the instant that it already reads for each pass (`pump_timed(began)`; `LinkLane::look`) and gives the largest since the last batch to both hosts with the next batch (`SlowStartDiag::note_gap`). The same row now reads 1,228 to 2,417 us, the scale of the parent. The gap is still counted only while a slow start runs; a gap that began before the slow start became active can count at the batch that finds it active, as it could at the parent.

#### Tests without root (fail before, pass after)

| Test | What it asks | Before (53b53d87) | After |
|---|---|---|---|
| `engine/fps-tcp-own/src/lib.rs` `a_pass_with_nothing_to_do_returns_while_the_lock_is_held` | holds the stack lock and calls `pump()` from another thread with nothing pending: it must return `false` within 3 s, take no lock, and be counted as free (`pass_free`, in the second commit) | the pass waits for the lock: `recv_timeout` of 3 s expires (checked by putting the parent's `lib.rs` back with only this test) | passes |
| `engine/fps-tcp-own/tests/receive_outside_lock.rs` `a_receive_that_blocks_does_not_hold_the_stack_lock` | a link whose `recv_batch` waits at a gate, with a lane thread pumping: `stats()`, `counters()`, `state()`, and `listen()` return within 3 s; then a handshake finishes | "stats() waited for a receive that blocks" after 12 s (checked on the parent's `lib.rs`) | passes |
| `lib.rs` `a_timer_armed_by_a_call_without_dirty_work_is_seen_when_due` | a connection in FIN_WAIT_2 whose session is dropped: the call leaves no work and the cache holds the timer; a pass takes no lock while it is not due; the clock passes `fin_wait2_us` and the next pass takes the lock and frees the connection; a server session dropped later leaves something for the next pass | does not compile before (it reads `Wake`); the behavior it guards is new | passes |

Tests that had to change, with the reason (each says so in its text):

- `lib.rs` `the_callers_of_a_handshake_are_counted_apart` asserted that an empty pass counts a call and no hold. An empty pass now counts none; it asserts that.
- `engine/fps-tcp-own/tests/own.rs` `a_pump_pass_reads_the_clock_before_each_of_its_steps` (bug #732) asserted four clock reads for an idle `pump()`. An idle pass now reads none. The test asserts that, then starts a connect and asserts at least four reads for each batch that ran the hosts (`stats().pump_passes`), which is the invariant of bug #732 (the clock is read before each step of a batch).
- `engine/fps-datapath/tests/memory.rs` (`ipv6_sessions_and_datagrams_complete_over_the_same_loop`) and `engine/fps-datapath/tests/udp_memory.rs` (`echo_sessions_complete_on_two_lanes_with_every_size_that_fits_a_frame`) read `udp_handled` right after the last answer and failed in 4 of 15 runs of `tests/memory.rs` and in 3 of 40 runs of `cargo test -p fps-datapath` with the change (`memory.rs` passed 25 of 25 at the parent; `udp_memory.rs` was not run at the parent). The splitter counts a datagram as handled after its hook delivered it, so the application can answer and the test can read the counter first; at the parent `stats()` waited for the pass of the lane, which holds the stack lock until the bump. The counters are 3 right after and 4 a moment later (`EARLY [4, 3] LATE [4, 4]` in 7 of 25 runs). Both tests now wait up to 5 s for the count. After that 60 runs of `cargo test -p fps-datapath` and 15 runs of the stack's lib, `own`, `api`, and the two lock tests passed with no failure. The same race exists for any reader of the splitter counters that expects them to be exact right after a delivery; none other is in the tree.
- `engine/fps-datapath/tests/lock_figures.rs`: asserts `pass_free > 0` and `<= loop_passes` (second commit).

Run: `cargo test -p fps-tcp-own -p fps-datapath -p fps-backend-afxdp -p fps-udp-own` passes, `cargo test -p fps-tcp` (interop with smol, the kernel interop rows, `lossy`, `bottleneck`, `own_workloads`, `netns`) passes in this sandbox (the netem rows skip: no `sch_netem`), `cargo test -p fps-agent --test stack_second` passes with the agent diff below applied. `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` are clean for the four crates.

#### The figure for passes that took no lock

`OwnStats::pass_free` (`6eff3b42`): lane passes (`run()` calls) that took no lock at all, written by the pumping thread with a load and a store. A pass is free or has at least one call of `LockCaller::Pass`, so `loop_passes` is about `pass_free` plus the passes that locked. Per second, `pass_free` against `lane passes` is the share of passes that left the lock alone, and `lk_pass_calls` per second is the batches that took it.

#### Agent line fields (not on main)

The agent diff for `fn stack_second` (`pass_free` on the `stack second` and `stack lock lane N` lines) is in `docs/handoff/TRN-41.md` on `wp/TRN-41-c3b` (PR #804). It is not on main, because the field it prints (`OwnStats::pass_free`) is not.

#### Host test, round 4 change 3

Where: the guest fps-qa06 as root (`bench/qa06/run.sh` calls `sudo -n`), one session, no agent flag. The parent and the change in two worktrees, with their build targets in the home directory of the guest and never in `/tmp` (a RAM tmpfs: the targets are large). `3cf09167` is the change alone and the arm of every pair; `6eff3b42` plus the agent diff above is a third arm that is run once, for `pass_free`. Build timeout 1800 s each (the parent and the change take about the time of change 2: a release build of `fps-agent`):

```
git worktree add ~/wt-trn41-p 53b53d87
git worktree add ~/wt-trn41-c 3cf09167
git worktree add ~/wt-trn41-h 6eff3b42
git -C ~/wt-trn41-h apply /path/of/the/agent-diff.patch
cargo build --release -p fps-agent --manifest-path ~/wt-trn41-p/Cargo.toml --target-dir ~/tgt-trn41-p
cargo build --release -p fps-agent --manifest-path ~/wt-trn41-c/Cargo.toml --target-dir ~/tgt-trn41-c
cargo build --release -p fps-agent --manifest-path ~/wt-trn41-h/Cargo.toml --target-dir ~/tgt-trn41-h
```

(The agent diff is the block above saved as a patch; the parent already prints the `send_*` fields and the `lk_*` lines. The comparison below reads `lk_*`, which both print.)

Three alternating pairs of 120 s at 90,000, no flag, parent first (each about 2.5 minutes, timeout 450 s each, 18 minutes in all):

```
bench/qa06/run.sh ~/trn41-c3/p1 --agent ~/tgt-trn41-p/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/c1 --agent ~/tgt-trn41-c/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/p2 --agent ~/tgt-trn41-p/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/c2 --agent ~/tgt-trn41-c/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/p3 --agent ~/tgt-trn41-p/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/c3 --agent ~/tgt-trn41-c/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
```

One run of 120 s of the head arm, for `pass_free` (about 2.5 minutes, timeout 450 s), and three runs of 60 s at 100,000 with the change alone (about 1.5 minutes each, timeout 300 s each):

```
bench/qa06/run.sh ~/trn41-c3/h1 --agent ~/tgt-trn41-h/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/c100k-1 --agent ~/tgt-trn41-c/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/c100k-2 --agent ~/tgt-trn41-c/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/c100k-3 --agent ~/tgt-trn41-c/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0
```

The throughput row, once per agent and twice alternating, parent first (the default ladder of 16, 64, and 256 flows, one repeat; the AF_XDP arm only; about 5 minutes each, timeout 900 s each):

```
bench/qa06/run.sh ~/trn41-c3/tp-p1 --agent ~/tgt-trn41-p/release/fps-agent --backends af_xdp --benchmarks throughput --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/tp-c1 --agent ~/tgt-trn41-c/release/fps-agent --backends af_xdp --benchmarks throughput --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/tp-p2 --agent ~/tgt-trn41-p/release/fps-agent --backends af_xdp --benchmarks throughput --repeat 1 --max-extensions 0
bench/qa06/run.sh ~/trn41-c3/tp-c2 --agent ~/tgt-trn41-c/release/fps-agent --backends af_xdp --benchmarks throughput --repeat 1 --max-extensions 0
```

Return a `tar czf` of each directory. Compare per second over seconds 20 to 115, pair by pair (the parent against the change of the same pair): the calls, the contended calls, the wait, and the hold by caller, the session duration, and the time slices of a worker for a session (the G0 decision asks for the last two with every A/B). The expected effect (vetting agent, cumulative with change 2): `lk_pass_calls` 7.3M to under 0.6M a second; the hold of the passes (`lk_pass_hold_ns`) at most 2.0 s/s; the app waits (accept, connect, session) at most 3.0 s/s; `lk_pass_wait_ns` from 0.84 to under 0.2 s/s; hub busy at most 0.60; the throughput row within 3% of the parent. `lk_pass_calls` and `lk_pass_holds` fall by design (an empty pass is no call), `pump_passes` of the stack falls with them, and the lane passes (`loop_passes`) do not. If `lk_pass_calls` stays above 2M a second, passes still find work to take the lock for, and the figure to read is the dirty flag against the timers, which the head arm's `pass_free` (and the difference between `loop_passes` and `pass_free`) says. Pass: verdict `pass`, `refused` 0, `handoff_dropped` 0, no signal exit, no overload event, and the throughput row at or above 97% of the parent.

### Change 3 as PR #804 (`wp/TRN-41-c3b`): 3b part 1 is dropped

This branch is the change 3 pull request. It was built for a three arm guest session on change 3b part 1 (callers other than the pass publish only what their call changed). The session ran on 2026-12-13, and the vetting of the same day (`docs/wiki/log/2026-12-13T1545-decision-trn-41-step-3-session-rule.md` on PR #805, plan text in `plan/work-packages.yaml` there) decided: **3b part 1 had no measured effect and is dropped; this branch keeps the merge of main, the vetting fixes and the test helpers, and becomes the change 3 pull request.** The step 3 session (main at spin 64, this head, this head with `lane-spin-passes 128`) then ran, and change 3 was not merged (see "The step 3 session and the verdict" below).

#### Change 3b part 1: the null result

The three arms were main at 256 (`d0934edd`), change 3 merged with main (`86683898`) and 3b part 1 (`ceca4c9a`), three rounds of 120 s at 90,000 each. 3b part 1 equalled change 3 on every figure, including the worker CPU per session: 17.4 to 17.6 us against 16.4 for main (change 3 alone: 17.1 to 17.5). The scan in `Inner::publish` is therefore not where the worker cost of change 3 sits.

#### The commits

| Commit | What | Behavior |
|---|---|---|
| `86683898` | merge of main (#800, #803, #796, #797, #799, #801) into change 3: change 3 at main | none |
| `ceca4c9a` | 3b part 1, the stack code and its three publish tests. Stays in history | reverted by `5d52358c` |
| `da824498` | the vetting fixes of change 3 (below), the receive time figure | none in the stack; two lines more on the agent's lines |
| `5d52358c` | revert of `ceca4c9a`: `Inner::publish` runs at every unlock again, as in change 3. The test helpers (`open_pair`, `quiet_pair`, `cache`, `hosts_say`) stay for the reset test | back to change 3 |
| `69ee9154` | `kick` stores `wake.work` before it notifies, with a test that fails before | drive mode hazard only |
| the head | the field offset test, this handoff, the log entry, the Transport paragraph | none |

#### The next suspect: a cache line shared by `wake` and the per pass fields

Record of the layout of `Shared` on the PR #804 branch (the suspect closed with the vetting of 2026-12-13, with no layout change). If not `publish`, the next suspect was a cache line that callers write and the pumping thread writes at every pass. Recorded only: **no layout change is made.** `shared_field_offsets_are_printed` in `engine/fps-tcp-own/src/lib.rs` prints the offsets (`cargo test -p fps-tcp-own --lib shared_field_offsets -- --nocapture`). Offsets from the start of `Shared` (size 3944, align 8; the `Arc` allocation is 16 byte aligned, so `Shared` starts at 0, 16, 32 or 48 mod 64, and the run showed 32):

| Field | Offset | Written by |
|---|---|---|
| `clock` | 0 | not written (an `Arc`) |
| `inner` (the stack mutex, with both hosts) | 16 | every caller |
| `links` (the lane's mutex) | 3584 | the pumping thread |
| `links.last_look` (16 bytes) | 3752 | the pumping thread, every pass |
| `links.max_gap_us` | 3800 | the pumping thread, when a gap is the largest so far |
| `wake.deadline` | 3808 | every holder of the lock, when it changed |
| `wake.work` | 3816 | every holder of the lock, when it changed; the pass clears it |
| `pass_free` | 3896 | the pumping thread, every free pass |
| `work` (the `Notify`, 32 bytes) | 3904 | callers (notify) and the driver |
| `pumped` | 3936 | every batch |

Finding, by line (64 bytes):

- `wake.work` and `wake.deadline` are 8 bytes apart and share a line at every start.
- `links.max_gap_us` (3800) shares the line of `wake` at starts 0, 16 and 48 mod 64, and sits on the line before it at 32 (the run). It is written only when a gap exceeds the largest so far, so rarely in steady running.
- `links.last_look`, written at every pass, is 56 bytes before `wake.deadline` and 64 before `wake.work` (the end of its 16 bytes is at 3768): never on their line.
- `pass_free` is 80 bytes after `wake.work` and `pumped` 120: never on their line.
- `clock` is 3.8 kB away.
- So `wake.work` shares a line with none of `clock`, `last_look`, `pass_free` and `pumped`, and with `max_gap_us` only at three of the four starts. The suspect as worded is not supported by the addresses. The `Notify` that callers write (`notify_one` on a session call that left work) and the driver waits on (3904 to 3936) shares a line with `pumped` at starts 0, 16 and 48 and with `pass_free` at starts 16, 32 and 48, and the pumping thread writes those two at every pass: that line is the candidate that this record does not exclude. Testing it needs the `Notify` or the counters on a line of their own, which is a change of layout and is not made here.

#### The vetting fixes of change 3 (`da824498`, `69ee9154`), each small

- `kick` stores `wake.work` before it notifies the driver, only when it is false (`69ee9154`, on change 3's code, where `kick` still reads `has_work()`). The stack lock is held when `kick` runs and `Inner::publish` writes the cache when the guard is released, after the notify, so in drive mode a driver woken at once could read `wake.work` unset and sleep with the work lost. Test `kick_stores_work_before_it_notifies_and_before_the_hold_ends`: it holds the lock, marks work through the host (a write), asserts the cache is still unset, calls `kick`, and asserts `wake.work` is set before the guard drops; a kick with nothing to do stores nothing. Checked on the code without the fix (`5d52358c` with the test added): it fails at "kick stored work before the guard dropped"; with the fix it passes.
- `an_abort_and_an_unlisten_leave_a_queued_reset_that_the_pass_is_told_of`: an abort and an unlisten queue a reset and mark nothing dirty (`has_dirty` is false), `has_work` sees the frame, and the end of the hold publishes it; the peer is reset by the next pass (its `work_changed` assert depended on 3b part 1 and is gone). The older timer test's last block takes the dirty path.
- The time of the receive outside the lock, next to the send (the plan's deliverable): `OwnStats::recv` (`RecvStats`: `recvs`, `ns`, `max_ns`), `OwnStack::take_recv_max_ns`, and on the agent `recv_calls`, `recv_ns`, `recv_max_ns` on the `stack second` line and each `stack lock lane` line (`LaneSecond::recv_max_ns`). Only a look that brought work is timed, from the instant the lane already reads for the pass, so an empty pass reads no clock. Tests: `lib.rs` `the_callers_of_a_handshake_are_counted_apart`, `tests/lock_figures.rs`, and the key list of `fps-agent/tests/stack_second.rs`.
- `tests/own.rs` `a_pump_pass_reads_the_clock_before_each_of_its_steps` (bug #732) takes its baseline of clock reads and of passes after the connect, so the connect's own read is not counted against the batches.
- `fps-datapath/tests/dns_scenarios.rs` `in_memory` waits, bounded to 3 s, for the lane counters it compares to settle, as `memory.rs` does.
- `lock_from` is gone (every caller passed `None`), and its doc and that of `pump_timed` no longer say that a caller passes `began` as the start of the wait.
- `Agent.md`: `lk_pass_calls` no longer counts empty passes; the `recv_*` rows.

#### Not run, and the flakes of this sandbox

Nothing ran on the guest. `cargo test` of `fps-tcp-own`, `fps-datapath`, `fps-backend-afxdp`, and `fps-agent` passes here, with these exceptions that are not the change's: `datapath_run` (`strike_conn_churn...`, `the_lanes_follow...`, `the_http1_and_dns_modules...`) failed in some runs while other workers loaded the two CPUs, with the succeeded count behind the attempted one (the counters race that `dns_scenarios.rs` had), and passed 6 of 6 and 5 of 5 on a quiet machine; main at `d0934edd` failed `the_lanes_follow_the_workers_of_the_plan` in 1 of 5 runs here as well. `tests/tls.rs` `a_client_process_and_a_server_process_with_one_seed_trust_each_other` fails when it is run twice within a minute (it listens on the fixed port 18856, which the kernel holds in TIME_WAIT) and passes after a pause.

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

### Round 3: change 1 alone, then the spin 32 diagnostic

Where: the guest fps-qa06, as root (`bench/qa06/run.sh` calls `sudo -n` itself); it moves `eth1` and `eth2` into namespaces for the run and back, and changes nothing else. A run at 90,000 for 120 s falls into the overload event in about 2 of 5 runs, and a run that falls is a result: return it whole. `--max-extensions 0` keeps qa06 from stepping a passing single level up by 10%. The runs are the same as those of AGT-32, so they are compared with `engine/fps-agent/results/agt-32-guest-2026-11-30/` (no flag) and with the spin 32 diagnostic (the same flags).

Change 1 alone is the commit 6307026c, the first commit of `wp/TRN-41-r3` (the lock figures come after it, and they cost CPU). Build that commit in its own worktree so that the build of the head does not replace it:

1. Build, any user, timeout 1800 s:

```
git worktree add /tmp/trn41-c1 6307026c
cargo build --release -p fps-agent --manifest-path /tmp/trn41-c1/Cargo.toml --target-dir /tmp/trn41-c1/target
```

2. Change 1 alone against the AGT-32 no flag runs: 120 s at 90,000, three repeats (about 7 minutes, timeout 900 s), and 60 s at 100,000 (about 3 minutes, timeout 600 s). No agent flag:

```
bench/qa06/run.sh /tmp/trn41-c1-120 --agent /tmp/trn41-c1/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 3 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-c1-100k --agent /tmp/trn41-c1/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0
```

3. The same with the spin 32 diagnostic (it is a diagnostic run, never compared or published as a level; `bench/qa06` marks it so):

```
bench/qa06/run.sh /tmp/trn41-c1s32-120 --agent /tmp/trn41-c1/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 3 --max-extensions 0 --agent-flag lane-spin-passes=32
bench/qa06/run.sh /tmp/trn41-c1s32-100k --agent /tmp/trn41-c1/target/release/fps-agent --backends af_xdp --benchmarks session_rate --levels session_rate=100000 --steady 60 --repeat 1 --max-extensions 0 --agent-flag lane-spin-passes=32
```

4. The lock figures (needs the agent additions of "Shared page notes" above applied to the checkout of the head of the PR; the cost of the counters is read from this): one run of 120 s at 90,000 with no flag, and one with spin 32 (about 2.5 minutes each, timeout 450 s each):

```
cargo build --release -p fps-agent
bench/qa06/run.sh /tmp/trn41-lk-120 --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0
bench/qa06/run.sh /tmp/trn41-lk-s32-120 --backends af_xdp --benchmarks session_rate --levels session_rate=90000 --steady 120 --repeat 1 --max-extensions 0 --agent-flag lane-spin-passes=32
```

Return, as `tar czf` of each directory (`/tmp/trn41-c1-120`, `/tmp/trn41-c1-100k`, `/tmp/trn41-c1s32-120`, `/tmp/trn41-c1s32-100k`, and the two of step 4 when they ran): the agent logs (`af_xdp/session_rate-<level>[.rN].both.log`), the plans, the `*.jsonl.gz` snapshot files, and the `fps-bench/v1` documents.

What the coordinator compares, per second over seconds 20 to 115 of each run of 120 s (the same window and method as the diagnostic above):

- Against the AGT-32 no flag runs (change 1 with no flag): lane CPU, `lock_contended`, hub busy, hub run queue wait, server and client worker run queue wait, slow passes, longest pass, hub lag. The expected effect of change 1: fewer locks for the hub (3 to 1 per session) and fewer for the client (3 to 1), so `lock_contended` and the hub's wait should fall, with an unchanged lane CPU. If `lock_contended` does not fall by about a third of the hub's and client's share, the change did not do what the arithmetic says.
- Against the spin 32 diagnostic (change 1 with spin 32): the same figures; the question is whether the rise of `lock_contended` and of the hub's busy time that spin 32 showed is smaller.
- Pass: verdict `pass`, `refused` 0 in the guard line, `handoff_dropped` 0, no signal exit, and the overload event (three seconds in a row below 90% of the offered rate). One run decides nothing at 100,000.
- Step 4: the lane CPU of the head against change 1 (the cost of the counters; an estimate of a few tenths of a vCPU, and a figure above 0.5 vCPUs means the counters change what they measure), then the three questions under "How to read the figures".

### Rounds 1 and 2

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
cargo test -p fps-tcp-own --lib
cargo test -p fps-datapath --test lock_figures
cargo test -p fps-tcp-own --test steady_rate
cargo test -p fps-datapath
python3 -I engine/fps-datapath/results/trn41/timeline.py bench/qa06/results/2026-11-29-fps-qa06/steady120 /tmp/out
python3 -I engine/fps-datapath/results/trn41/event.py engine/fps-datapath/results/trn41/guest-2026-11-29b
cargo test -p fps-tcp-own --test steady_rate
cargo test --release -p fps-tcp-own --test steady_rate accept_stall_probe -- --ignored --nocapture
```

## Round 4: the ladder at 64, the post-merge session, and step 4 (2026-12-13; raw files committed)

Results: `engine/fps-datapath/results/trn41/guest-2026-12-13-l64/README.md`.

- **Ladder at main (spin 64), 3 × 60 s per level, 105,000 to 140,000:** all 18 runs held, 0 failed, 0 refused, hub `reset_queue_full` 0, server lowest second at or above 99.3% of offered. No overload up to 140,000 on the guest.
- **Low rate 5,000:** client p50 348 to 349 µs at 64 against 204 to 205 at 256 (`d0934edd`); server p50 174 to 176 against 60; client p99 lower at 64. 64 stays (vetting). The cost is the length of a lane sleep: about 86 µs for `idle_sleep` 30 and about 55 µs for 1, the 55 being the default 50 µs timer slack plus the wake up.
- **Throughput row:** within 1%.
- **Diagnostic `lane-idle-sleep-us=1` at 90,000:** client p50 6.6 to 7.6% lower in all three pairs, p99 within 5% in two; pair 3 of main had a tail episode (p99.9 30 ms) that goes into the cause statement.
- **Step 4 (next):** each lane thread sets its timer slack (`PR_SET_TIMERSLACK`, 1 ns by default, a new `DatapathConfig` setting, the flag `lane-timer-slack-ns`), `LoopStats` gains the slack read back and the measured sleep time, and one session sweeps `idle_sleep` 30, 10 and 3 against main at 5,000, 45,000, 90,000 and 100,000 with an R arm at 256 at 5,000. The rule is the plan item that starts "Step 4 is one pull request".
- **Dropped:** steps 5 and 6 of the order (conditional on the closing run), the overload-step run at `f52d1fe2`.

## Round 4, step 4: the lane timer slack and the measured sleep

The contract is the plan item of TRN-41 that starts "Step 4 is one pull request" (with the method item that starts "From 2026-12-13 a change of behavior"). Branch `wp/TRN-41-s4` from `15b6b4c0`. Two commits in one pull request.

**TRN commit** (`engine/fps-backend-afxdp`, `engine/fps-datapath`):

- `fps_backend_afxdp::set_timer_slack_ns(ns)` and `timer_slack_ns()` in the `sys` module (`prctl` `PR_SET_TIMERSLACK` and `PR_GET_TIMERSLACK`, the crate's pattern: `cvt`, a `SAFETY` comment on each block, a unit test `a_thread_sets_and_reads_back_its_timer_slack`). The setter refuses 0, because the kernel reads 0 as "back to the default of the process". `deny.toml` and the dependencies are unchanged (`libc` was already a dependency).
- `DatapathConfig::lane_timer_slack_ns`, 1 by default, 0 leaves the thread as it is. `run_lane` sets it first thing and reads it back.
- `LoopStats::timer_slack_ns` (read back by the lane thread) and `LoopStats::sleep_ns` (the total measured time of the idle sleeps: `Instant`, which is `CLOCK_MONOTONIC` on Linux, read before and after each sleep). `sleep_ns / sleeps` is the length of one sleep.
- `idle_sleep` stays 30 µs and `spin_passes` stays 64.
- Test without root on memory ports: `engine/fps-datapath/tests/timer_slack.rs`. `a_lane_thread_runs_with_a_timer_slack_of_1_ns` reads the slack of the lane thread as 1 from `LoopStats::timer_slack_ns` (the thread's own `PR_GET_TIMERSLACK`), and also from `/proc/<tid>/timerslack_ns` where that file is readable. The file of another thread needs `CAP_SYS_NICE` (the first CI run failed on it with `EPERM`), so the test reads it only as a cross check; it passes as uid 65534 with no capabilities. Before the change: a first version that read only `/proc` ran unchanged at `15b6b4c0` as root and **failed** with `left: 50000, right: 1`; the final file does not compile at `15b6b4c0` (`no field timer_slack_ns on type LoopStats`, `no field lane_timer_slack_ns on type DatapathConfig`). After the change all four pass. Three more tests: the default is 1 and the lane reads it back with `sleep_ns >= sleeps * 30,000`; 0 leaves the slack that the thread inherits; a set value (2,500) is the slack of the thread.

**Coordinator style commit** (`engine/fps-agent`, `docs/wiki/Agent.md`, one line of `bench/qa06/qa06.py`):

- Flag `--lane-timer-slack-ns N` (0 to 10,000,000, default 1), `Tuning::lane_timer_slack_ns`.
- Settings line with no flag: `fps-agent: stack settings lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 1 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0`.
- `stack second` line: `sleep_ns` after `sleeps` (total over the lanes). Each `stack lock lane N second T` line ends with `lane_sleeps S lane_sleep_ns NS lane_timer_slack_ns K`. The lane summary at the end of the run: `... sleeps S sleep_ns NS timer_slack_ns K pass_max_us ...`.
- `bench/qa06/qa06.py` `AGENT_FLAGS` accepts `lane-timer-slack-ns` (so `--agent-flag lane-timer-slack-ns=0` gives the arm with the old slack, if the coordinator wants it). No other bench change.
- Agent tests: `main.rs` (the flag sets its one field, the range), `backend.rs` (the default is 1, the flag changes only that field, the settings line), `tests/stack_second.rs` (`the_lines_carry_the_measured_sleep_and_the_timer_slack_of_the_lane`: with no flag the lane line reads `lane_timer_slack_ns 1`, with 2,500 it reads 2,500, and `sleep_ns` is at least 30 µs a sleep).

On the sandbox host (not the guest; no session was run) an idle agent lane measured `sleep_ns / sleeps` of about 50 µs with slack 1 (`sleeps 58634 sleep_ns 2933186573` in the memory run of `fps-agent` tests): the timer slack is gone from the length, and the rest is the wake up on this host. The guest session (arms A, B, B10, B3, R; the rule in the plan item) is the coordinator's.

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
| 2026-11-30 | claude-t41r3 | claimed #774, round 3 | 6307026c | change 1 (the addresses), then the lock figures; the Shared page notes hold the agent additions |
| 2026-11-30 | claude-t41r3 | vetting fixes of round 3 | see PR #790 | stale text, README figures per contended call and the drift caveat, bucket 14 and 15, the 300 ms margin, the agent test of the `lk_*` keys and the lane lines, `accept` skips a stale handle |
| 2026-12-13 | claude-219443 | claimed #774, round 4 step 2 | 9c0bfd95 | the spin default 32 (TRN commit), the agent tests and the settings line, the host test |
| 2026-12-13 | coordinator | step 2 amended to 64 and measured | 7959d3af | the sweep picked 64; the formal A/B passed every session clause; the vetting merges 64 |
| 2026-12-13 | claude-4a1f7c | claimed #774, first event times per second (the follow-up to round 4 step 1) | see the PR | the lease of claude-219443 (PR #802, held by the coordinator) was expired, and `claim` took the card without `takeover` |
| 2026-12-13 | coordinator | ladder at 64 and the post-merge session read; vetting: 64 stays, step 4 (timer slack), closing conditions | c93c1106 | #804 closed unmerged |
| 2026-12-13 | claude-t41s4 | claimed #774, round 4 step 4 | see the PR | lane timer slack (TRN commit, test fails before), the flag, the lines, the Agent page, the qa06 flag |
| 2026-12-14 | coordinator | step 4 session read (52 runs, 0 failed); vetting returned step 4, #812 open; closing run next at main | df761d49 | `guest-2026-12-14-s4/` |
| 2026-12-14 | coordinator | closing run, runs after it and the diagnostic session published; file checks done; package closed | 3e431690 | `bench/qa06/results/2026-12-14-fps-qa06*`, `guest-2026-12-14-closing/` |
