# TRN-41 round 4, step 3 session: main at 64 against change 3 (PR #804), on the guest, 2026-12-13

The raw files are in this directory: `raw/trn41-st3/` and the build logs `raw/st3-build-*.log`. `SHA256SUMS` holds the SHA-256 of every raw file as the runs wrote it on the guest; the committed copies have MAC addresses replaced by `<removed>` and the jsonl gzipped, so check them against the sums after undoing both. The figures below were computed on the guest from these files, and a spot check from the committed copies (the low-rate run lr1 main of the post-merge session) reproduces them.

Session 19:44 to 20:30 UTC, fps-qa06, forced AF_XDP, 8 workers, `--max-extensions 0`, `steal.sh` running, no build during the runs. A discarded run of 60 s at 90,000 opened the session. All 25 runs had 0 failed sessions, and no server-side second was below 85% of its median. The figures are per second over seconds 20 to 115 of a 120 s run and 15 to 58 of a 60 s run. Durations are in µs, from the jsonl histograms.

Arms:

- A: main `81405bcf` (change 2, step 1, first event times per second, `spin_passes` 64), no flag.
- B: the head of PR #804, `6fdb1412` (change 3 at main, the vetting fixes), `spin_passes` 64, no flag.
- B128: the binary of B with `--agent-flag lane-spin-passes=128`.

The guest was paused from 15:39 to 19:39 UTC (the host disk was full). A at 64 reproduces the 64 arm of step 2 within 1%, so the pause left no mark on the figures.

## 90,000, 120 s, three rounds (client mean / p50 / p99 / p99.9, then server mean / p50 / p99)

| Arm | Round | Client mean / p50 / p99 / p99.9 | Server mean / p50 / p99 |
|---|---|---|---|
| A | 1 | 507 / 429 / 1682 / 2520 | 301 / 236 / 1173 |
| A | 2 | 512 / 434 / 1682 / 2468 | 304 / 239 / 1178 |
| A | 3 | 513 / 435 / 1688 / 2488 | 304 / 238 / 1181 |
| B | 1 | 586 / 483 / 1991 / 2838 | 350 / 262 / 1443 |
| B | 2 | 586 / 482 / 1989 / 2862 | 350 / 262 / 1441 |
| B | 3 | 583 / 485 / 1927 / 2726 | 348 / 265 / 1398 |
| B128 | 1 | 582 / 453 / 2330 / 3554 | 338 / 229 / 1697 |
| B128 | 2 | 583 / 451 / 2370 / 3652 | 340 / 228 / 1734 |
| B128 | 3 | 583 / 451 / 2376 / 3686 | 340 / 229 / 1736 |

Lock, lane and worker figures (ranges over the three rounds):

| Figure | A | B | B128 |
|---|---|---|---|
| Pass hold (s/s) | 2.31 to 2.33 | 1.51 | 1.47 to 1.48 |
| Hub busy | 0.64 | 0.52 | 0.51 |
| Lane sleeps per second | 13.9k to 14.3k | 19.2k to 20.0k | 11.7k to 11.9k |
| Lane passes per second | 4.8M | 5.6M (`pass_free` 5.3M to 5.4M) | 8.5M (`pass_free` 8.3M) |
| Lane CPU | 4.87 to 4.89 | 4.52 to 4.57 | 5.16 to 5.18 |
| Worker CPU per session (µs) | 18.7 to 19.0 | 19.2 to 19.3 | 18.4 |
| Worker slices per session | 3.30 to 3.33 | 2.76 to 2.78 | 2.93 to 2.99 |
| Server worker run-queue wait | 1.24 to 1.26 | 1.52 to 1.53 | 1.40 to 1.43 |
| Client worker run-queue wait | 1.54 to 1.56 | 1.83 to 1.84 | 1.82 to 1.85 |

## 100,000, 60 s, three A/B pairs

| Arm | Client mean / p50 / p99 (three runs) | Server p50 | Hub busy |
|---|---|---|---|
| A | 548 / 465 / 1794, 556 / 473 / 1783, 557 / 470 / 1838 | 254 to 258 | 0.70 to 0.71 |
| B | 637 / 528 / 2136, 641 / 530 / 2148, 639 / 530 / 2136 | 292 to 293 | 0.60 |

## 45,000, 60 s, three rounds

| Arm | Client mean / p50 / p99 (three rounds) | Server p50 |
|---|---|---|
| A | 380 / 319 / 1527, 380 / 318 / 1537, 380 / 319 / 1537 | 174 to 175 |
| B | 374 / 326 / 1403, 370 / 326 / 1357, 371 / 329 / 1328 | 180 to 183 |
| B128 | 402 / 305 / 1728, 419 / 311 / 1837, 397 / 305 / 1712 | 142 |

## The rule (plan, #805)

Both B and B128 trip it. B at 90,000: client p50 +11 to +13% and client p99 +14 to +18% against A. B128: client p99 +38 to +41%.

## Reading

Change 3 did not merge. The decision of 2026-12-13T2100 has the verdict. The client p99 rises with the spin count in every run of change 3 (change 2's lock figures fell as planned, and the sessions are slower). The mechanism is not settled. The leading inference is that the workers run through instead of blocking on the lock, that client and server worker i share a vCPU, and that a lane sleep costs about 80 to 90 µs with the default 50 µs timer slack.
