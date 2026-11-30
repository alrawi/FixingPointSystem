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

## A/B of change 1 in one session, 120 s at 90,000, alternating

Agents built from 108ca706 (before change 1, `m0`) and 6307026c (change 1 alone, `c1`). The figures are per second over seconds 20–115:

| Run | Verdict | Lane CPU | lock_wait | lock_contended | Hub busy | Hub runq | Server worker runq | Client worker runq |
|---|---|---|---|---|---|---|---|---|
| m0-1 | pass | 5.86 | 5.34 | 388,512 | 0.87 | 0.30 | 1.23 | 1.51 |
| c1-1 | pass | 5.75 | 6.67 | 340,382 | 0.84 | 0.25 | 1.30 | 1.66 |
| m0-2 | **fell** (1,231,156 failed) | 5.81 | 5.45 | 316,684 | 0.93 | 0.27 | 1.04 | 1.47 |
| c1-2 | pass | 5.81 | 6.51 | 334,922 | 0.83 | 0.26 | 1.30 | 1.65 |
| m0-3 | pass | 5.88 | 5.15 | 380,709 | 0.86 | 0.30 | 1.22 | 1.49 |
| c1-3 | pass | 5.77 | 6.53 | 330,524 | 0.83 | 0.25 | 1.30 | 1.65 |

- **Change 1 raises the summed lock wait in every pair**: +25% (pair 1), +19% (pair 2, where m0 fell) and +27% (pair 3). That is above the 15% the vetting agent set, so change 1 goes back to it.
- At the same time, contended calls fall 12–13%, hub busy falls by about 0.03 s, hub run queue wait falls, and worker run queue wait rises.
- The code before change 1 also fell at 90,000 (m0-2), so the fall is not caused by change 1.

MAC addresses are removed.
