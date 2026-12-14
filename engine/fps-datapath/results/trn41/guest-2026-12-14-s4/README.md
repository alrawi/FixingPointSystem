# TRN-41 round 4, step 4: the lane timer slack and the idle sleep, on the guest, 2026-12-14

Returned by the vetting of 2026-12-14 (`docs/wiki/log/2026-12-14T0530-decision-trn-41-step-4-returned.md`); PR #812 is not merged.

The raw run directories (`~/trn41-s4` on the guest, 630 files with the build log, the script and `df`) follow in their own PR, as #813 did, because the laptop's sign-in was stale when they were to be copied. Until then the guest's list of every raw file (`SHA256SUMS.raw`, 630 lines) has SHA-256 `7593fb137bfadadc09c8a485c027332d11958e5dcc2757a690c42bbcfd83d311`, and the analysis output `analyze-s4.out` (from `../guest-2026-12-12-r4/analyze.py`) has `76f67af7eb0b4f3d979ce40b963063f7e41f8b215f6dd7361b38c4ccc1365c75`. Both land with the raw files.

Session 03:35 to 05:10 UTC, fps-qa06 (8 vCPU), forced AF_XDP, 8 workers, `--max-extensions 0`, `steal.sh` running, a discarded run of 60 s at 90,000 first, no build during the runs, 22 GB free on the guest's disk. Three rounds in rotating arm order (A B B10 B3, B B10 B3 A, B10 B3 A B; R last at 5,000), levels interleaved by round: 60 s at 5,000, 45,000 and 100,000, 120 s at 90,000. Figures per second over seconds 15 to 58 (60 s) and 20 to 115 (120 s); durations in µs from the jsonl histograms.

| Arm | Binary | sha256 of `fps-agent` |
|---|---|---|
| A | main `81405bcf` (engine code that of main `df761d49`; `spin_passes` 64, `idle_sleep` 30 µs, inherited slack) | `395750b07d6cec35fffcad7029d28b70627d035292c818b045637bcb806236c7` |
| B, B10, B3 | head of #812 `436e977f` (slack 1 ns), no flag / `--agent-flag lane-idle-sleep-us=10` / `=3` | `c474eead61fe05c277aea83a12cb3a3284d4ddbee1c889cd0bb795ff86366738` |
| R (5,000 only) | `d0934edd` (`spin_passes` 256) | `7c358b3b04110b37ebbd5579bdc2aed73fff097821982d0ceb7200ae8be650fc` |

All 52 runs exited 0 with 0 failed sessions. No server-side second was below 85% of offered (the lowest server second of every run is at least 99% of offered), so no run had three seconds in a row below 90%. Hub `reset_queue_full` and `syn_dropped_backlog` were 0 in every run, and the completed rate of every arm is within 1% of A at every level.

## Client p50 / p99, rounds r1 / r2 / r3

| Level | A | B | B10 | B3 | R |
|---|---|---|---|---|---|
| 5,000 p50 | 360 / 361 / 359 | 200 / 202 / 200 | 140 / 142 / 141 | 134 / 135 / 135 | 205 / 206 / 204 |
| 5,000 p99 | 683 / 687 / 694 | 670 / 405 / 673 | 327 / 603 / 390 | 308 / 303 / 344 | 821 / 803 / 819 |
| 45,000 p50 | 317 / 319 / 318 | 269 / 269 / 269 | 269 / 259 / 271 | 245 / 245 / 246 | |
| 45,000 p99 | 1518 / 1481 / 1471 | 1631 / 1555 / 1571 | 1661 / 1622 / 1688 | 1579 / 1618 / 1599 | |
| 90,000 p50 | 436 / 439 / 439 | 366 / 370 / 371 | 396 / 392 / 369 | 382 / 385 / 376 | |
| 90,000 p99 | 1679 / 1662 / 1677 | 1600 / 1590 / 1591 | 1650 / 1636 / 1612 | 1585 / 1601 / 1546 | |
| 100,000 p50 | 473 / 479 / 471 | 411 / 417 / 411 | 467 / 483 / 464 | 439 / 424 / 427 | |
| 100,000 p99 | 1785 / 1819 / 1781 | 1731 / 1716 / 1746 | 1833 / 10872 / 1836 | 1693 / 1821 / 1738 | |

Server p50 at 5,000: A 182 to 185, B 96 to 97, B10 and B3 66 to 67, R 59 to 61. Server p99 at 45,000: A 939 / 921 / 911, B 957 / 935 / 940, B3 934 / 939 / 943. At 45,000 the client p99 of B is 7.4%, 5.0% and 6.8% above A, of B10 9.4 to 14.8%, of B3 4.0 to 9.3%. Round 2 of B10 at 100,000 is a tail episode (client p99.9 39.6 ms, server p99.9 39.6 ms), with no fall and 0 failed.

## Rule B1

- (a) 45,000, 90,000 and 100,000, client p50 and p99 not above A by more than 5% in two of three rounds: **no arm of the head passes** (the 45,000 p99 of B passes in one round only).
- (b) completed rate, failures, server seconds, hub resets: every arm passes.
- (c) 5,000, client p50 not above R by more than 10% and client p99 not above A by more than 10%, two of three: B, B10 and B3 pass.

So no arm meets (a) and (b) and the result returns to the vetting agent.

## Lane and worker figures (per second, ranges over the rounds)

| Level | Arm | Sleeps | Measured sleep (µs each) | Passes | Lane CPU (vCPU) | Lane run-queue wait (s/s) | Worker CPU per session (µs) | Hub busy |
|---|---|---|---|---|---|---|---|---|
| 5,000 | A | 88.7k–88.8k | not timed | 2.53M–2.54M | 1.10 | 0.02 | 21.0–21.2 | 0.02 |
| 5,000 | B | 214.5k–215.0k | 32.4 | 2.74M–2.77M | 1.40–1.41 | 0.03 | 21.8–22.1 | 0.02 |
| 5,000 | B10 | 557k–560k | 12.2 | 3.04M–3.05M | 2.09–2.11 | 0.04 | 22.9–23.3 | 0.02 |
| 5,000 | B3 | 1.234M–1.238M | 5.3 | 3.75M–3.76M | 3.69–3.70 | 0.12 | 30.1–30.2 | 0.02 |
| 5,000 | R | 77.3k–77.5k | not timed | 5.03M–5.12M | 1.91–1.93 | 0.03 | 22.3–22.6 | 0.02 |
| 45,000 | A | 39.6k–39.9k | not timed | 6.47M–6.49M | 4.03–4.04 | 0.84 | 21.2–21.3 | 0.24–0.25 |
| 45,000 | B | 78.6k–78.9k | 36.8–36.9 | 7.44M–7.45M | 4.45–4.46 | 1.07 | 20.7 | 0.24 |
| 45,000 | B10 | 145k–168k | 15.5–15.6 | 6.78M–7.88M | 4.84–5.04 | 1.33–1.37 | 20.9–21.0 | 0.26–0.28 |
| 45,000 | B3 | 379k–383k | 6.3–6.4 | 8.29M–8.31M | 5.43 | 1.22–1.23 | 21.0–21.1 | 0.27 |
| 90,000 | A | 14.0k–14.2k | not timed | 4.81M–4.84M | 4.87–4.88 | 1.91–1.92 | 19.0–19.1 | 0.65 |
| 90,000 | B | 26.4k–27.4k | 38.4–38.5 | 6.01M–6.11M | 5.24–5.25 | 1.85–1.86 | 17.6–17.8 | 0.60–0.61 |
| 90,000 | B10 | 36.4k–44.5k | 17.2–17.7 | 5.82M–6.31M | 5.41–5.47 | 1.97–2.08 | 18.3–19.6 | 0.62–0.66 |
| 90,000 | B3 | 65.4k–71.0k | 8.5–8.7 | 5.92M–6.15M | 5.57–5.61 | 2.04–2.09 | 19.3–19.6 | 0.65–0.66 |
| 100,000 | A | 12.0k–12.4k | not timed | 4.39M–4.47M | 4.90–4.91 | 2.01–2.05 | 18.1–18.3 | 0.71–0.72 |
| 100,000 | B | 19.8k–20.3k | 39.5–39.8 | 5.31M–5.39M | 5.27–5.28 | 2.02–2.03 | 17.6–17.8 | 0.68–0.69 |
| 100,000 | B10 | 22.7k–26.7k | 19.3–21.2 | 4.79M–4.85M | 5.23–5.34 | 2.27–2.33 | 19.0–19.7 | 0.76–0.77 |
| 100,000 | B3 | 44.0k–50.4k | 9.4–9.7 | 5.16M–5.41M | 5.49–5.52 | 2.19–2.23 | 18.7–19.3 | 0.72–0.74 |

Worker run-queue wait and slices per session at 45,000 (server worker / client worker): A 15.7–15.8 / 18.5–18.7 µs and 1.76–1.77 / 1.95–1.97 slices; B 14.5–14.6 / 17.7–17.8 µs and 1.66–1.67 / 1.88; B10 14.3–15.2 / 17.5–18.6 µs and 1.64–1.68 / 1.87–1.95; B3 13.7 / 16.9 µs and 1.64 / 1.96–1.97. The workers of B wait less per session than those of A at 45,000, so these files do not support the inference that the lane wake ups take CPU from the workers there; the cause of the p99 rise at 45,000 stays open.

## Lock figures at 90,000 (round 1) and 100,000 (round 2)

| Run | Hold / wait (s/s) | Lock calls | Contended | Lock wait (s/s) | Wait/hold by caller: pass, accept, connect, session | Worker / hub slices per session | Client mean / p99.9 | Server mean / p99.9 |
|---|---|---|---|---|---|---|---|---|
| 90k A | 2.342 / 0.486 | 5.38M | 369k | 3.69 | 0.49/2.34, 0.45/0.03, 0.71/0.04, 2.05/0.11 | 3.30 / 0.373 | 512 / 2460 | 304 / 1781 |
| 90k B | 2.279 / 0.378 | 6.66M | 333k | 3.12 | 0.38/2.28, 0.40/0.02, 0.62/0.03, 1.71/0.09 | 3.38 / 0.382 | 445 / 2450 | 258 / 1732 |
| 90k B10 | 2.457 / 0.473 | 6.41M | 394k | 3.81 | 0.47/2.46, 0.47/0.03, 0.74/0.04, 2.13/0.12 | 3.26 / 0.363 | 472 / 2492 | 268 / 1766 |
| 90k B3 | 2.454 / 0.424 | 6.62M | 393k | 3.68 | 0.42/2.45, 0.46/0.03, 0.72/0.04, 2.07/0.11 | 3.29 / 0.362 | 454 / 2618 | 256 / 1810 |
| 100k A | 2.518 / 0.497 | 4.91M | 353k | 4.11 | 0.50/2.52, 0.51/0.03, 0.82/0.04, 2.28/0.12 | 3.14 / 0.329 | 563 / 2628 | 333 / 1920 |
| 100k B | 2.525 / 0.410 | 5.86M | 348k | 3.75 | 0.41/2.52, 0.48/0.03, 0.77/0.03, 2.09/0.11 | 3.22 / 0.333 | 498 / 2578 | 285 / 1856 |

The other rounds are in `analyze-s4.out`, which lands with the raw files.
