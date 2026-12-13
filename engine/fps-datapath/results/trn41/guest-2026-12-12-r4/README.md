# TRN-41 round 4, change 2, on the guest, 2026-12-12 (provisional)

**Provisional.** The raw run directories and build logs are not in this commit: the laptop's sign-in was stale when they were to be copied out of the guest. They are on the guest's disk in `~/res-r4/` (a second copy in `~/res-r4-copy/`), with the binaries in `~/tgt-r4b` and `~/tgt-r4c`. `SHA256SUMS` holds the SHA-256 of every raw file as the runs wrote it, so the later commit can be checked as the same data. The raw files land, and the figures are recomputed, before the A/B of the next change is submitted.

These are fps-qa06 runs with forced AF_XDP, 8 workers, the memory guard at its default, `--max-extensions 0` and no agent flag, all in one guest session (`run.sh`):

- `b-1..3`: the parent 13a872c9 (round 3 merged, no change 2), 120 s at 90,000;
- `c-1..3`: change 2 alone (df5229d4, the send outside the stack lock), 120 s at 90,000, alternating with `b`;
- `c-100k`: change 2 alone, 3×60 s at 100,000;
- `head`: the PR head 53b53d87 (change 2, its counters and the agent's send fields), 120 s at 90,000.

Every run passed with 0 failed sessions (from the reason-labelled `sessions.failed` counters of the jsonl). The first A/B of this change (2026-11-30) was lost: the guest was shut down while the project was paused, and its results were in the guest's `/tmp`, which is a RAM tmpfs of 7.9 GB. The build targets of this run are on the guest's disk, and each result was copied to disk when the runs ended.

`analyze.py` computes every figure here; `analyze.out` is its output. Lock figures are per second over seconds 20 to 115 of a 120 s run (15 to 58 of a 60 s run). Session durations are in µs, from the `sessions.duration` histograms of the jsonl over the same window (the jsonl runs about one second behind the log's second).

## The three pairs at 90,000

| Pair | Arm | Pass hold (s/s) | Pass wait | Lock wait (all callers) | Contended calls | Hub busy | Lane passes | Client mean / p50 / p99 / p99.9 | Server mean / p50 / p99 / p99.9 |
|---|---|---|---|---|---|---|---|---|---|
| 1 | parent | 3.26 | 0.75 | 6.10 | 314k | 0.81 | 7.94M | 636 / 497 / 2544 / 4528 | 367 / 256 / 1951 / 3686 |
| 1 | change 2 | 1.97 | 0.23 | 2.95 | 287k | 0.57 | 8.71M | 588 / 426 / 2672 / 8180 | 318 / 199 / 1989 / 5000 |
| 2 | parent | 3.37 | 0.82 | 6.47 | 322k | 0.83 | 7.46M | 646 / 515 / 2584 / 4042 | 375 / 268 / 1990 / 3644 |
| 2 | change 2 | 1.98 | 0.24 | 3.02 | 298k | 0.58 | 8.76M | 560 / 426 / 2390 / 3780 | 300 / 199 / 1807 / 3204 |
| 3 | parent | 3.33 | 0.77 | 6.32 | 318k | 0.83 | 7.62M | 643 / 515 / 2532 / 4002 | 374 / 266 / 1963 / 3604 |
| 3 | change 2 | 1.96 | 0.23 | 2.94 | 291k | 0.57 | 8.91M | 555 / 422 / 2362 / 3728 | 298 / 198 / 1793 / 3178 |

The method item's bars are met: the pass hold falls in all three pairs, from 3.26–3.37 to 1.96–1.98 s/s (about 40%); the client p50 falls by 14–18% in all three; the client p99 falls in two of three (pair 1: +5%); the completed rate is not lower. The pass wait falls from 0.75–0.82 to 0.23–0.24, the summed lock wait from 6.1–6.5 to 2.9–3.0, and the hub's busy time from 0.81–0.83 to 0.57–0.58, already under the 0.60 of the round's trigger. The wait by caller falls for every caller (session 3.5–3.7 to 1.65–1.69, connect 1.2 to 0.67, accept 0.66–0.68 to 0.40–0.41).

The lane makes 8.7M–8.9M passes a second against 7.5M–7.9M (the `passes` figure). Since this change a busy pass takes the lock once for each batch, so `lk_pass_calls` (9.2M–9.4M) counts batches and is 0.5M above `passes`; before it, the two were equal. The hold of the pass leaves out the last batch of a busy pass that moved nothing (it is counted and not timed), which the vetting puts at most at 0.15 of the 1.3 s/s fall. Lane CPU rose from 5.62–5.67 to 5.83–5.84 vCPU, worker slices per completed session from 3.02–3.04 to 3.12–3.14, and hub slices per session from 0.29 to 0.36.

## Low seconds

`analyze.py` counts, for each side, the seconds whose completed sessions are below 85% of the run's median (jsonl lines 15 to 8 before the end):

- **The server side has none in any run**, either arm, at 90,000 or 100,000. Its lowest second is 89,302–89,370 at 90,000 and 99,348–99,403 at 100,000.
- **The client side** has 1 (parent pair 3), 14 (change 2 pair 1, four below half), 2, 4 and 1 (the three runs at 100,000), and 0 in the others.

These client seconds are **snapshot seconds, not falls**. Each worker sends its snapshot on its own tick (`engine/fps-runtime/src/worker.rs`) and the main loop takes the snapshots that have arrived (`engine/fps-runtime/src/runtime.rs`), so a late client worker is missing from one second and counted twice in the next. Every listed value is k/8 of the offered rate (22,329 and 22,467 are 2/8, 44,879 is 4/8, 67,975 and 75,031 are 6/8, 62,359 is 5/8, 49,863 is 4/8), and the seconds near 78,500 that every run of both arms has are 7/8. A fall shows on the server side, with unquantized values and failed sessions, as in G0 (`../guest-2026-11-30-g0/`).

The checks on the guest agree: in every run here the largest `server_accept_queued` is 43–123, `syn_dropped_backlog` is 0, and the memory guard's peak live sessions are 632–3,396 (c-1: 1,298, server accept queue 123).

What change 2 pair 1 and the head do show is a mild episode in the tail: client p99.9 of 8.2 ms and 9.1 ms against 3.7–4.5 ms in the other runs at 90,000, with 0 failed. The vetting found the same signature before change 2 in round 3's change 1 repeat 3 (p99.9 11.0 ms). The vetting counts such episodes in 3 of 16 runs of 120 s at 90,000 with no flag before change 2 and 2 of 4 with it (one-sided Fisher p = 0.25): not shown to be caused by change 2, and open. `bench/qa06` has no fall detector that reads the server side; the method item needs one.

## 100,000

The three runs of 60 s with change 2 alone completed 100,031–100,032 sessions a second with 0 failed. Pass hold 2.15–2.23 s/s, hub busy 0.66–0.69, client mean 638–655 µs, p99 2698–2792 µs, p99.9 4152–5340 µs. One session does not make a sustained level.

## The head

The head (change 2 with its counters and the agent's send fields) reads like change 2 alone: pass hold 1.99, hub busy 0.58, 8.86M passes, client mean 598 µs and p50 432 µs. The sends outside the lock took 1.07 s a second summed over the lanes (`send_ns`), time that the hold counted before this change. The longest pass of the second, 20.7 ms, is no stall: `pass_max_second_us` spans the batches of a pass with the lock free between them since this change. The longest hold of the pass was 4.4 ms (`lk_pass_hold_max_ns`), as in the other runs (2.5–4.5 ms).
