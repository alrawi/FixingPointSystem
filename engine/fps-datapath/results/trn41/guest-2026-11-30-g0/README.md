# TRN-41 guest job G0, 2026-11-30

These runs are on fps-qa06, using forced AF_XDP, 8 workers, the memory guard at its default, no agent flag, and `--max-extensions 0`.

## Six runs of 60 s at 100,000, main 13a872c9 (rounds 1–3, with the lock lines)

Runs 1–3, 5 and 6 passed with 0 failed. **Run 4 fell** (1,206,115 failed). The fall starts in second 30. Each row below is one second of the stack second line, summed over the 8 stacks:

| s | accept queue | hub lag us | accept wait s | pass hold s | session wait s | pass wait s | longest pass us | longest accept wait us | longest pass hold us | slow passes | hub busy | hub CPU |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 27 | 20 | 4,211 | 0.690 | 3.402 | 3.449 | 0.672 | 1,853 | 1,853 | 1,124 | 10 | 0.86 | 0.19 |
| 28 | 33 | 3,672 | 0.693 | 3.364 | 3.425 | 0.648 | 2,867 | 1,822 | 2,691 | 24 | 0.85 | 0.19 |
| 29 | 28 | 4,484 | 0.694 | 3.446 | 3.559 | 0.657 | 1,897 | 1,595 | 1,898 | 22 | 0.87 | 0.19 |
| 30 | 16,138 | 39,085 | 0.824 | 3.522 | 3.766 | 1.050 | 9,661 | 7,194 | 5,364 | 320 | 0.96 | 0.13 |
| 31 | 31,092 | 27,884 | 0.862 | 2.452 | 1.732 | 0.845 | 13,564 | 23,226 | 9,049 | 408 | 1.00 | 0.05 |
| 32 | 32,748 | 28,895 | 0.878 | 2.081 | 1.526 | 0.691 | 16,182 | 22,358 | 9,657 | 306 | 1.00 | 0.03 |

Every figure moves within second 30: the longest pass, the longest pass hold, the longest accept wait, the hub lag and the pass wait. As at 100,000 on AGT-32, one second does not order them.

- **Every lane shows it at once.** The longest wait of a pass for its own lock is 3.2–4.5 ms on all eight lanes in second 30. In the 275 seconds of the five runs that passed, the lane with the shortest such wait never exceeds 0.85 ms, and no second has more than two lanes above 2.5 ms.
- **The sums do not mark it.** The summed lock wait of second 30 (7.3 s) lies inside the range of passing seconds (4.4–8.0 s). The vetting agent's reading is in `docs/wiki/log/2026-11-30T2200-decision-trn-41-g0-change-1-stays-fall-on-all-lanes.md`.

## A/B of change 1 in one session, 120 s at 90,000, alternating

Agents built from 108ca706 (before change 1, `m0`) and 6307026c (change 1 alone, `c1`). The figures are per second over seconds 20–115:

m0-2 fell in second 88, so the pairs are read over seconds 20–85, before that fall. The vetting agent recomputed these figures, per second:

| per second, s 20–85 | m0-1 | c1-1 | m0-2 | c1-2 | m0-3 | c1-3 |
|---|---|---|---|---|---|---|
| Verdict of the run | pass | pass | fell (s 88) | pass | pass | pass |
| lock_wait (s) | 5.57 | 6.72 | 6.02 | 6.35 | 5.33 | 6.49 |
| lock_contended | 396,166 | 342,026 | 400,000 | 329,289 | 387,368 | 328,814 |
| Wait per contended call (us) | 14.0 | 19.6 | 15.1 | 19.3 | 13.8 | 19.7 |
| Hub CPU (s) | 0.218 | 0.176 | 0.214 | 0.178 | 0.217 | 0.178 |
| Hub busy − hub CPU (s) | 0.659 | 0.662 | 0.686 | 0.642 | 0.650 | 0.654 |
| Server worker slices per session | 1.23 | 1.42 | 1.24 | 1.41 | 1.22 | 1.40 |
| Client worker slices per session | 1.52 | 1.68 | 1.55 | 1.67 | 1.51 | 1.65 |
| Lane passes (M) | 8.56 | 7.74 | 8.13 | 8.00 | 8.67 | 7.81 |
| Client session duration, mean / p50 / p99 (us) | 780 / 634 / 2,798 | 715 / 575 / 2,738 | 815 / 669 / 2,916 | 686 / 554 / 2,588 | 759 / 614 / 2,718 | 696 / 561 / 2,638 |
| Server session duration, mean (us) | 396 | 415 | 413 | 397 | 387 | 404 |

- **Lock wait and contention:** with change 1 the summed lock wait rises by +21%, +5% and +22%, and the contended calls fall by 14–18%.
- **Shorter client sessions:** the client session is 8–16% shorter at the mean, 9–17% at the median, and 2–11% at p99.
- **Hub:** it uses 0.04 s less CPU and is blocked as long as before.
- **Workers:** they get a session earlier and park more often, which is where the added wait is counted.

The vetting agent judged change 1 beneficial and kept it.

The round 3 README read the rise of the lock wait between sessions as drift. Part of that rise is change 1.

MAC addresses are removed.
