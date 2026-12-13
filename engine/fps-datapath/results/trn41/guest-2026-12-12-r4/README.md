# TRN-41 round 4, change 2, on the guest, 2026-12-12

These are fps-qa06 runs with forced AF_XDP, 8 workers, the memory guard at its default, `--max-extensions 0` and no agent flag, all in one guest session (`run.sh`):

- `b-1..3`: the parent 13a872c9 (round 3 merged, no change 2), 120 s at 90,000;
- `c-1..3`: change 2 alone (df5229d4, the send outside the stack lock), 120 s at 90,000, alternating with `b`;
- `c-100k`: change 2 alone, 3×60 s at 100,000;
- `head`: the PR head 53b53d87 (change 2, its counters and the agent's send fields), 120 s at 90,000.

Every run passed with 0 failed sessions. The first A/B of this round (2026-11-30) was lost: the guest was shut down while the project was paused, and its results were in the guest's `/tmp`, which is a RAM tmpfs. The build targets of this run are on the guest's disk (`~/tgt-*`) and the results were copied to disk as soon as the runs ended.

`analyze.py` computes the figures; `analyze.out` is its output. Lock figures are per second over seconds 20 to 115 of a 120 s run (15 to 58 of a 60 s run). Session durations are in µs, from the `sessions.duration` histograms of the jsonl over the same window.

The raw run directories (jsonl, logs, summaries) are not in this commit: the laptop's sign-in was stale when they were to be copied out of the guest. They are kept on the guest disk under `~/res-r4/` and will be added in a later commit.

## The three pairs at 90,000

| Pair | Arm | Pass hold (s/s) | Pass wait | Lock wait (all kinds) | Hub busy | Pass calls | Client mean / p50 / p99 / p99.9 | Server mean / p50 / p99 / p99.9 |
|---|---|---|---|---|---|---|---|---|
| 1 | parent | 3.26 | 0.75 | 6.10 | 0.81 | 7.94M | 636 / 497 / 2544 / 4528 | 367 / 256 / 1951 / 3686 |
| 1 | change 2 | 1.97 | 0.23 | 2.95 | 0.57 | 9.20M | 588 / 426 / 2672 / 8180 | 318 / 199 / 1989 / 5000 |
| 2 | parent | 3.37 | 0.82 | 6.47 | 0.83 | 7.46M | 646 / 515 / 2584 / 4042 | 375 / 268 / 1990 / 3644 |
| 2 | change 2 | 1.98 | 0.24 | 3.02 | 0.58 | 9.26M | 560 / 426 / 2390 / 3780 | 300 / 199 / 1807 / 3204 |
| 3 | parent | 3.33 | 0.77 | 6.32 | 0.83 | 7.62M | 643 / 515 / 2532 / 4002 | 374 / 266 / 1963 / 3604 |
| 3 | change 2 | 1.96 | 0.23 | 2.94 | 0.57 | 9.41M | 555 / 422 / 2362 / 3728 | 298 / 198 / 1793 / 3178 |

The method item's condition holds: the pass hold falls in all three pairs, from 3.26–3.37 to 1.96–1.98 s/s (about 40%). The pass wait falls from 0.75–0.82 to 0.23–0.24, the summed lock wait from 6.1–6.5 to 2.9–3.0, and the hub's busy time from 0.81–0.83 to 0.57–0.58. The lane makes more passes (9.2M–9.4M against 7.5M–7.9M), as it waits less for the lock.

Sessions are shorter with change 2 in all three pairs at the mean and the median: the client mean by 7–14% and the client p50 by about 17%, the server p50 by about 25%. The tails fell in pairs 2 and 3 (client p99 by 7%, p99.9 by 6–7%) and rose in pair 1 (client p99 +5%, p99.9 +81%), which had falls (below). The time slices a session took did not change (3.0 against 3.1 worker slices per completed client session).

## Falls

Every run, both arms, has seconds near 78,500 completed sessions; they read as the edge of the sample interval and not as falls. Below 85% of the offered rate:

- parent: one second in pair 3 (67,975);
- change 2 at 90,000: 14 seconds in pair 1, three of them below half the rate (22,329, 22,467, 44,879); none in pairs 2 and 3;
- change 2 at 100,000: 2, 4 and 1 seconds (lowest 62,359, 49,863 and 75,031);
- head: none.

Falls were intermittent before this change (round 3 and G0 found them on all eight lanes in the same second), and one run with deep falls out of three does not show that change 2 causes them. It does not show that it does not, either: the falls of pair 1 are deeper than any of the parent's here. The head's run had a pass of 20.7 ms and a client p99.9 of 9.1 ms with no second below 85%. These stay open for the next changes of the round.

## 100,000

The three runs of 60 s with change 2 alone completed 100,031–100,032 sessions a second with 0 failed. Pass hold 2.15–2.23 s/s, hub busy 0.66–0.69, client mean 638–655 µs, p99 2698–2792 µs, p99.9 4152–5340 µs. One session does not make a sustained level.

## The head

The head (change 2 with its counters and the agent's send fields) reads like change 2 alone: pass hold 1.99, hub busy 0.58, 9.36M passes, client mean 598 µs and p50 432 µs. The counters cost nothing that one run can show.
