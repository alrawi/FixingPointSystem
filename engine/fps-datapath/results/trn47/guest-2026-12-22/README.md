# TRN-47: the session of 2026-12-22 (a measurement with no candidate)

First reading of bug #857 (client p99 at 93,200 and 139,800 since TRN-46) and of the slower percent at 5,000 with a lane timer slack of 1 ns. It decides no default and nothing merges from it. The method and what it answers are the TRN-47 entry of `plan/work-packages.yaml`.

- 06:40 to 07:46 UTC, 49 runs: a discarded run, part 1 (30), part 2 (12), part 3 (6).
- (a) **R differs from F at 139,800**: client p99 and p99.9 above, p50 below.
- (b) **The cost of TRN-46 is there again** at both levels, and also with slack 1 (R1 against M1).
- (c) The slower percent with slack 1 is there before TRN-46 as after it, and is **not called larger** since TRN-46.
- (d) **Not answered.** The sessions over 1 ms that R1 has more than R (S) are not above zero in the traced pairs.

## The answers, as the rule bounds them

A difference is named only when it has the same direction in three of three rounds and its mean is larger than the range of the three rounds of either arm.

### (a) R against F at 139,800

Named: R is above F on the client p99 by 5.0, 3.7 and 2.6% (mean 3.8%, 123 µs; ranges 24 and 64 µs) and on the p99.9 by 7.5, 4.2 and 3.0%, and below F on the p50 by 1.8, 1.9 and 2.3%. At 93,200 no difference is shown on the p99 or the p99.9; the p50 of R is 1 to 4 µs (0.2 to 0.6%) above that of F, which the rule names.

### (b) The cost of TRN-46

| Pair, client p99 | 93,200 by round (mean) | 139,800 by round (mean) |
|---|---|---|
| R against M | +7.7, +7.7, +9.2% (+8.2%), named | +18.7, +19.0, +18.1% (+18.6%), named |
| F against M | +9.6, +8.5, +7.8% (+8.6%), named | +13.0, +14.8, +15.1% (+14.3%), named |
| R1 against M1 | +10.7, +12.2, +11.6% (+11.5%), named | +23.9, +23.1, +11.5% (+19.2%), named |
| R1 against M | -3.3, -2.1, -3.6% (-3.0%), named | +7.3, +7.8, +7.2% (+7.4%), named |

- The p50 of R is below that of M by 10.3% at 93,200 and by 17.4% at 139,800 (means).
- R1 against M is a figure only: on the p99 R1 is below M at 93,200 and above M at 139,800, and on the p99.9 it is above M at both (means +4.4 and +15.7%). It closes no bug and is no reason for a default.
- At 139,800 the third round of M1 has a p99 of 2,752 µs against 2,476 and 2,504, which is why R1 against M1 moves less in that round.

### (c) The slower percent at 5,000

The share of client sessions over 1 ms with slack 1 is above that without it in every round, before TRN-46 (M1 less M: +0.330, +0.200, +0.122 points) as after it (R1 less R: +0.180, +0.200, +0.171). The second is not larger in three of three rounds by more than the range of either (0.207 and 0.029 points), so it is **not called larger**.

The client p99 of R1 against R at 5,000 reads +4.6, +5.2 and +3.3% here. It is **no second reading of clause (1) of TRN-45**: the return of 2026-12-22 stands, and a later package reads the rounds of both sessions together.

### (d) Late timer, late start or neither

**Not answered.** S, the sessions over 1 ms that R1 has more than R in the median second of a traced pair, is -1, 0 and -1. It is not above zero in any pair (part 2 has 3, 6 and 2 in the same rounds), so by the rule the tracer has changed the effect and no cause is stated as found in the trace.

The tables below give the late timer and late start counts as recorded. R1 has 16, 19 and 19 more late starts over 500 µs than R in the median second, and no more late timers in that second. **These counts are not the cause of the slower percent, and nothing here shows that they are one:** in the traced runs the effect that they would have to explain was not there.

## What limits these figures

- **Tracer trial runs.** The coordinator ran the tracer on the guest in six short runs before the rule of TRN-47 was fixed. They and their figures are described in `docs/wiki/log/2026-12-22T0618-decision-trn-45-returned-trn-47-reading.md`. They are no part of this session.
- **F is a rebuild.** Its sha256 differs from the one recorded for `9de2203b` on 2026-12-20 (table below). M and R have the hashes recorded on 2026-12-21.
- **What the script kept.** `wake.bt` keeps the CPU, and what the CPU switched away from, only for events over 200 µs, and the CPU maps are not split by class. The count of each second is kept only over 500 µs; over 200 and 900 µs there are totals. "On the CPU before" is the thread that the CPU switched from to start the late one, not everything that ran during its wait.
- **Length of a trace.** `trn47.sh` passes 45, and the script's interval probe leaves after its 46th tick, so a trace has 46 full seconds. Rates are totals over 46 s; the median second is of those 46.
- **Lost events.** `trn47.sh` runs `bpftrace` with `--no-warnings`, so a warning would not be in `trace.err`. What the files show: 9 probes attached, no `lost_events` record, exit 0 in each of the six. No run was treated as void.
- **Steal by second.** The offset between the clock of `steal.tsv` and that of the snapshots comes from the first event times of 18 runs of F and R (spread -0.021 to +0.026 s, printed by `extract.py tables`). `steal.tsv` has one sample a second, so the steal of a second is exact to about one second.
- **Void runs.** None. Every run has exit 0, the settings line of its arm, 16 lanes and the slack of its arm.

## Session

- fps-qa06 at 16 vCPUs, the two E810 ports, forced AF_XDP, 16 workers, no lanes flag, `--max-extensions 0`, `steal.sh` running, in the order of `raw/trn47/exits.txt` (the script is `raw/trn47/trn47.sh`).
- M = `2f4f6ea1` (main before TRN-46), F = `9de2203b` (its first head), R = `2b411f30` (its merged head), no flag. M1 and R1 are M and R with `--agent-flag lane-timer-slack-ns=1`: diagnostic arms, no bar, no cell of QA-06.

## Raw files

- `raw/SHA256SUMS`: the SHA-256 of each of the 607 raw files as the runs wrote it. The SHA-256 of that list is `8380981d1fb47531448f7bad27edd703d90c6db7dea18d7ee968c5c6892bf071`.
- `raw/SHA256SUMS.published`: the same files as published, in the repository and in the archive (jsonl gzipped, MAC addresses replaced by `<removed>`). 98 of the 607 files differ from their line in `SHA256SUMS`, a gzipped jsonl being compared after decompression.
- `raw/trn47/`: every file of every run that is neither an agent log nor a jsonl histogram (among them `wake.bt`, `wakesum.py`, `trn47.sh` and the `*.trace.json` and `*.trace.err` of part 3), and the jsonl histograms, gzipped, of the runs of record (`p1-*-M`, `-F`, `-R`) and of every run at 5,000 (`p2-*`, `p3-*`). Check them with `cd raw/trn47 && sha256sum --ignore-missing -c ../SHA256SUMS.published`.
- `raw/ARCHIVES.sha256`: name, size and SHA-256 of the one archive of all raw files of this session, `trn47.tgz` (45,021,680 bytes, `68bdade36952825de8cdce3f2f7abf72925ae6812b8b8d15ed290e2ea8cadfd2`). The archive is not committed; a release that holds it is the owner's (D13). Identical copies are on the guest and on the owner's laptop.
- `lines.txt.gz` (for every run the window boundary and last `stack second` and `stack lock lane` lines, the last `stack lane` and `datapath lane` lines, the settings line, the final totals, and one `extract:` line) and `seconds.tsv.gz` (sessions per second of the runs with no committed jsonl; for part 2 also the client sessions over 1 and 2 ms and the steal ticks of each second) are written by [`../extract.py`](../extract.py): `python3 -I ../extract.py tables <unpacked archive>/trn47 <out>`.
- Every table below is the output of `python3 -I ../extract.py report .`, which reads only committed files (also the `binaries.sha256` of `../../trn46/`).

## How the figures are read

- Percentiles (µs) are the difference of the cumulative histograms at the two ends of the window, with the decoder of `../../trn41/guest-2026-12-13-s1/analyze.py`: seconds 15 to 58 of a 60 s run, 20 to 115 of a 120 s run. For M1 and R1 of part 1 and the discarded run they are read from the `extract:` line.
- Server count is the server `sessions.succeeded` of the last snapshot. Lowest server second is `min_share` of `server_seconds` in `af_xdp.json` (the lowest second of the steady phase as a share of the offered rate). Steal % is `steal_pct` there.
- Lane, hub, worker and lock figures are per second between the two `stack second` lines nearest the window's ends (lane CPU in vCPU, waits and hub busy in seconds a second). Worker slices are `sworker_slices` plus `cworker_slices` per completed server session. Hub depth, resets, drops and offers at a full queue are those of the last line; M has no offer field.

## Tables
### The binaries

| Arm | Commit | This session | 2026-12-20 | 2026-12-21 |
|---|---|---|---|---|
| M, M1 | `2f4f6ea1` | `a726e67ae7967a9ebda72ed46e2bd816fa5fcee5246a174ecedaf28b7b7dcd0d` | not run | `a726e67ae7967a9ebda72ed46e2bd816fa5fcee5246a174ecedaf28b7b7dcd0d` |
| F | `9de2203b` | `0540c38756a7c7eb37615ac45495531fbaa76fabc7154fa6a608553a3959d248` | `23379d4a0b7ab5ed3d4fcc18f55adc21dfb5bffa4072a2bbb43f706a0d4ffd8d` | not run |
| R, R1 | `2b411f30` | `23e0992a23e726ddbb40d456ff51ddacb00b687b8cb2628fec2a94ae4ca35d42` | not run | `23e0992a23e726ddbb40d456ff51ddacb00b687b8cb2628fec2a94ae4ca35d42` |

### Run checks (from the files)

- 49 runs in `exits.txt`, 49 distinct, exit codes ['0'].
- First to last snapshot: 06:40:29 to 07:46:14 UTC.
- Offer bound runs: 0 of 49.
- Steal over `steal.tsv`: 1950 ticks of 6107731 (0.032%), 3914 samples.

| Arm | Settings line (`stack settings`) | Lanes | Slack read back | Runs |
|---|---|---|---|---|
| F | `lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0` | 16 | 50000 | 6 |
| M | `lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0` | 16 | 50000 | 10 |
| M1 | `lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 1 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 1` | 16 | 1 | 9 |
| R | `lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0` | 16 | 50000 | 12 |
| R1 | `lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 1 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 1` | 16 | 1 | 12 |

### Every run

Latency in µs over the window of the run.

| Run | Client p50 / p99 / p99.9 | Server p50 / p99 / p99.9 | Server count | Failed c / s | Lowest server second | Lanes, slack ns | Lane CPU | Lane rq wait | Worker slices | Worker rq wait | Lock wait | Hub busy | Hub depth max | Full queue: resets / SYN drops / offers | Steal % |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| discard-93200-M | 708 / 2430 / 3618 | 382 / 1844 / 2882 | 5827281 | 0 / 0 | 99.2% | 16, 50000 | 10.67 | 2.12 | 3.27 | 6.73 | 2.51 | 0.522 | 21 | 0 / 0 / n/a | 0.000 |
| p1-r1-93200-M | 709 / 2420 / 3516 | 382 / 1849 / 2856 | 5827281 | 0 / 0 | 99.0% | 16, 50000 | 10.69 | 2.15 | 3.27 | 6.72 | 2.56 | 0.533 | 17 | 0 / 0 / n/a | 0.000 |
| p1-r1-93200-F | 633 / 2652 / 3980 | 394 / 2162 / 3410 | 5827281 | 0 / 0 | 99.2% | 16, 50000 | 11.26 | 1.95 | 3.46 | 7.21 | 2.95 | 0.001 | 21 | 0 / 0 / 0 | 0.000 |
| p1-r1-93200-R | 637 / 2606 / 3840 | 365 / 2056 / 3260 | 5827281 | 0 / 0 | 99.0% | 16, 50000 | 10.98 | 1.94 | 3.42 | 7.16 | 2.35 | 0.001 | 20 | 0 / 0 / 0 | 0.000 |
| p1-r1-93200-M1 | 616 / 2114 / 3162 | 332 / 1575 / 2544 | 5827281 | 0 / 0 | 99.1% | 16, 1 | 11.80 | 2.08 | 3.35 | 5.60 | 2.56 | 0.565 | 21 | 0 / 0 / n/a | 0.000 |
| p1-r1-93200-R1 | 569 / 2340 / 3572 | 330 / 1849 / 3074 | 5827281 | 0 / 0 | 98.9% | 16, 1 | 12.10 | 1.96 | 3.52 | 5.96 | 2.49 | 0.001 | 18 | 0 / 0 / 0 | 0.000 |
| p1-r1-139800-M | 878 / 2858 / 4112 | 429 / 2072 / 3250 | 8739359 | 0 / 0 | 99.6% | 16, 50000 | 11.00 | 2.52 | 2.61 | 7.71 | 5.08 | 0.797 | 36 | 0 / 0 / n/a | 0.000 |
| p1-r1-139800-F | 738 / 3230 / 4664 | 464 / 2672 / 4028 | 8739359 | 0 / 0 | 99.2% | 16, 50000 | 11.68 | 2.34 | 3.14 | 8.23 | 6.65 | 0.001 | 37 | 0 / 0 / 0 | 0.000 |
| p1-r1-139800-R | 725 / 3392 / 5016 | 421 / 2712 / 4172 | 8739359 | 0 / 0 | 99.4% | 16, 50000 | 11.54 | 2.40 | 3.11 | 8.16 | 5.78 | 0.001 | 32 | 0 / 0 / 0 | 0.000 |
| p1-r1-139800-M1 | 771 / 2476 / 3656 | 381 / 1789 / 2904 | 8739359 | 0 / 0 | 99.4% | 16, 1 | 11.89 | 2.60 | 2.77 | 6.54 | 5.13 | 0.811 | 32 | 0 / 0 / n/a | 0.000 |
| p1-r1-139800-R1 | 675 / 3068 / 4836 | 394 / 2422 / 3968 | 8739359 | 0 / 0 | 99.4% | 16, 1 | 12.29 | 2.59 | 3.38 | 6.85 | 5.98 | 0.001 | 40 | 0 / 0 / 0 | 0.000 |
| p1-r2-93200-R1 | 570 / 2372 / 3682 | 331 / 1865 / 3124 | 5827281 | 0 / 0 | 98.6% | 16, 1 | 12.08 | 1.97 | 3.52 | 5.99 | 2.49 | 0.001 | 19 | 0 / 0 / 0 | 0.000 |
| p1-r2-93200-M1 | 614 / 2114 / 3218 | 331 / 1582 / 2566 | 5827281 | 0 / 0 | 99.0% | 16, 1 | 11.79 | 2.08 | 3.36 | 5.56 | 2.55 | 0.565 | 21 | 0 / 0 / n/a | 0.000 |
| p1-r2-93200-R | 635 / 2610 / 3844 | 364 / 2052 / 3254 | 5827281 | 0 / 0 | 99.1% | 16, 50000 | 10.99 | 1.92 | 3.42 | 7.13 | 2.35 | 0.001 | 19 | 0 / 0 / 0 | 0.000 |
| p1-r2-93200-F | 634 / 2630 / 3870 | 394 / 2146 / 3338 | 5827281 | 0 / 0 | 99.1% | 16, 50000 | 11.17 | 1.92 | 3.46 | 7.26 | 2.88 | 0.001 | 20 | 0 / 0 / 0 | 0.000 |
| p1-r2-93200-M | 708 / 2424 / 3460 | 382 / 1843 / 2842 | 5827281 | 0 / 0 | 99.1% | 16, 50000 | 10.67 | 2.14 | 3.28 | 6.73 | 2.53 | 0.525 | 17 | 0 / 0 / n/a | 0.000 |
| p1-r2-139800-R1 | 671 / 3082 / 4668 | 391 / 2436 / 3964 | 8739359 | 0 / 0 | 99.2% | 16, 1 | 12.30 | 2.56 | 3.36 | 6.88 | 5.89 | 0.001 | 36 | 0 / 0 / 0 | 0.000 |
| p1-r2-139800-M1 | 768 / 2504 / 3724 | 382 / 1819 / 2986 | 8739359 | 0 / 0 | 99.4% | 16, 1 | 11.90 | 2.61 | 2.79 | 6.53 | 5.18 | 0.805 | 36 | 0 / 0 / n/a | 0.000 |
| p1-r2-139800-R | 725 / 3404 / 5048 | 422 / 2738 / 4176 | 8739359 | 0 / 0 | 99.5% | 16, 50000 | 11.51 | 2.44 | 3.12 | 8.14 | 5.75 | 0.001 | 31 | 0 / 0 / 0 | 0.000 |
| p1-r2-139800-F | 739 / 3284 / 4844 | 465 / 2712 / 4128 | 8739359 | 0 / 0 | 99.4% | 16, 50000 | 11.66 | 2.38 | 3.13 | 8.22 | 6.64 | 0.001 | 30 | 0 / 0 / 0 | 0.000 |
| p1-r2-139800-M | 876 / 2860 / 4086 | 428 / 2092 / 3280 | 8739359 | 0 / 0 | 99.5% | 16, 50000 | 11.01 | 2.51 | 2.61 | 7.75 | 5.08 | 0.789 | 33 | 0 / 0 / n/a | 0.000 |
| p1-r3-93200-F | 634 / 2614 / 3850 | 394 / 2130 / 3338 | 5827281 | 0 / 0 | 99.0% | 16, 50000 | 11.14 | 1.93 | 3.46 | 7.23 | 2.85 | 0.001 | 18 | 0 / 0 / 0 | 0.000 |
| p1-r3-93200-R1 | 567 / 2336 / 3634 | 330 / 1836 / 3090 | 5827281 | 0 / 0 | 99.2% | 16, 1 | 12.06 | 1.94 | 3.52 | 5.95 | 2.44 | 0.001 | 20 | 0 / 0 / 0 | 0.000 |
| p1-r3-93200-M | 710 / 2424 / 3452 | 382 / 1853 / 2848 | 5827281 | 0 / 0 | 99.1% | 16, 50000 | 10.70 | 2.17 | 3.27 | 6.74 | 2.57 | 0.531 | 17 | 0 / 0 / n/a | 0.000 |
| p1-r3-93200-R | 636 / 2648 / 3984 | 365 / 2082 / 3354 | 5827281 | 0 / 0 | 99.2% | 16, 50000 | 11.04 | 1.96 | 3.43 | 7.10 | 2.40 | 0.001 | 30 | 0 / 0 / 0 | 0.000 |
| p1-r3-93200-M1 | 611 / 2094 / 3118 | 330 / 1562 / 2530 | 5827281 | 0 / 0 | 98.6% | 16, 1 | 11.86 | 2.06 | 3.38 | 5.50 | 2.56 | 0.567 | 18 | 0 / 0 / n/a | 0.000 |
| p1-r3-139800-F | 741 / 3294 / 4860 | 466 / 2716 / 4124 | 8739359 | 0 / 0 | 99.5% | 16, 50000 | 11.66 | 2.37 | 3.10 | 8.29 | 6.65 | 0.001 | 34 | 0 / 0 / 0 | 0.000 |
| p1-r3-139800-R1 | 671 / 3068 / 4684 | 391 / 2422 / 3970 | 8739359 | 0 / 0 | 99.2% | 16, 1 | 12.30 | 2.57 | 3.42 | 6.75 | 5.85 | 0.001 | 33 | 0 / 0 / 0 | 0.000 |
| p1-r3-139800-M | 878 / 2862 / 4064 | 429 / 2084 / 3258 | 8739359 | 0 / 0 | 99.6% | 16, 50000 | 10.99 | 2.52 | 2.61 | 7.75 | 5.09 | 0.790 | 30 | 0 / 0 / n/a | 0.000 |
| p1-r3-139800-R | 724 / 3380 / 5004 | 421 / 2708 / 4136 | 8739359 | 0 / 0 | 99.0% | 16, 50000 | 11.53 | 2.41 | 3.13 | 8.14 | 5.82 | 0.001 | 31 | 0 / 0 / 0 | 0.000 |
| p1-r3-139800-M1 | 768 / 2752 / 4156 | 391 / 1997 / 3268 | 8739359 | 0 / 0 | 99.3% | 16, 1 | 11.89 | 2.79 | 2.97 | 6.15 | 5.36 | 0.803 | 26 | 0 / 0 / n/a | 0.000 |
| p2-r1-5000-M | 507 / 878 / 1505 | 290 / 620 / 965 | 610395 | 0 / 0 | 96.5% | 16, 50000 | 2.29 | 0.02 | 5.04 | 0.12 | 0.03 | 0.016 | 3 | 0 / 0 / n/a | 0.000 |
| p2-r1-5000-R | 504 / 887 / 1612 | 289 / 626 / 1037 | 610395 | 0 / 0 | 96.6% | 16, 50000 | 2.31 | 0.02 | 5.08 | 0.12 | 0.02 | 0.000 | 3 | 0 / 0 / 0 | 0.000 |
| p2-r1-5000-M1 | 334 / 971 / 2708 | 216 / 542 / 1210 | 610395 | 0 / 0 | 96.6% | 16, 1 | 3.11 | 0.02 | 5.37 | 0.13 | 0.03 | 0.017 | 3 | 0 / 0 / n/a | 0.100 |
| p2-r1-5000-R1 | 331 / 928 / 2023 | 216 / 557 / 1097 | 610395 | 0 / 0 | 96.5% | 16, 1 | 3.13 | 0.02 | 5.39 | 0.13 | 0.03 | 0.000 | 3 | 0 / 0 / 0 | 0.100 |
| p2-r2-5000-R1 | 332 / 909 / 1897 | 215 / 542 / 1066 | 610395 | 0 / 0 | 96.6% | 16, 1 | 3.14 | 0.02 | 5.39 | 0.13 | 0.03 | 0.000 | 4 | 0 / 0 / 0 | 0.100 |
| p2-r2-5000-M1 | 333 / 930 / 2288 | 216 / 514 / 1041 | 610395 | 0 / 0 | 96.6% | 16, 1 | 3.11 | 0.02 | 5.37 | 0.13 | 0.03 | 0.017 | 4 | 0 / 0 / n/a | 0.100 |
| p2-r2-5000-R | 502 / 864 / 1463 | 288 / 623 / 987 | 610395 | 0 / 0 | 96.7% | 16, 50000 | 2.30 | 0.02 | 5.07 | 0.12 | 0.02 | 0.000 | 4 | 0 / 0 / 0 | 0.000 |
| p2-r2-5000-M | 506 / 879 / 1595 | 290 / 618 / 974 | 610395 | 0 / 0 | 96.7% | 16, 50000 | 2.29 | 0.02 | 5.04 | 0.12 | 0.03 | 0.016 | 4 | 0 / 0 / n/a | 0.000 |
| p2-r3-5000-R | 504 / 872 / 1406 | 289 / 627 / 967 | 610395 | 0 / 0 | 96.5% | 16, 50000 | 2.30 | 0.02 | 5.08 | 0.12 | 0.02 | 0.000 | 4 | 0 / 0 / 0 | 0.000 |
| p2-r3-5000-M | 507 / 877 / 1612 | 290 / 618 / 977 | 610395 | 0 / 0 | 96.5% | 16, 50000 | 2.29 | 0.02 | 5.06 | 0.12 | 0.03 | 0.016 | 4 | 0 / 0 / n/a | 0.000 |
| p2-r3-5000-R1 | 332 / 901 / 2110 | 216 / 523 / 1066 | 610395 | 0 / 0 | 96.6% | 16, 1 | 3.13 | 0.02 | 5.39 | 0.13 | 0.03 | 0.000 | 3 | 0 / 0 / 0 | 0.100 |
| p2-r3-5000-M1 | 332 / 889 / 2278 | 215 / 503 / 981 | 610395 | 0 / 0 | 96.5% | 16, 1 | 3.11 | 0.02 | 5.37 | 0.13 | 0.03 | 0.017 | 4 | 0 / 0 / n/a | 0.100 |
| p3-r1-5000-R | 510 / 876 / 1969 | 293 / 625 / 1033 | 310858 | 0 / 0 | 96.6% | 16, 50000 | 2.40 | 0.02 | 5.06 | 0.12 | 0.03 | 0.000 | 4 | 0 / 0 / 0 | 0.000 |
| p3-r1-5000-R1 | 338 / 824 / 1754 | 220 / 505 / 968 | 310858 | 0 / 0 | 96.6% | 16, 1 | 3.31 | 0.03 | 5.41 | 0.13 | 0.03 | 0.000 | 4 | 0 / 0 / 0 | 0.100 |
| p3-r2-5000-R | 509 / 867 / 1733 | 292 / 624 / 972 | 310858 | 0 / 0 | 96.6% | 16, 50000 | 2.38 | 0.02 | 5.07 | 0.12 | 0.03 | 0.000 | 4 | 0 / 0 / 0 | 0.000 |
| p3-r2-5000-R1 | 338 / 854 / 2088 | 220 / 506 / 998 | 310858 | 0 / 0 | 96.6% | 16, 1 | 3.31 | 0.03 | 5.38 | 0.13 | 0.03 | 0.000 | 5 | 0 / 0 / 0 | 0.100 |
| p3-r3-5000-R | 508 / 858 / 1590 | 292 / 621 / 962 | 310858 | 0 / 0 | 96.6% | 16, 50000 | 2.39 | 0.02 | 5.06 | 0.12 | 0.03 | 0.000 | 4 | 0 / 0 / 0 | 0.000 |
| p3-r3-5000-R1 | 335 / 811 / 1643 | 219 / 498 / 944 | 310858 | 0 / 0 | 96.5% | 16, 1 | 3.29 | 0.03 | 5.38 | 0.13 | 0.03 | 0.000 | 4 | 0 / 0 / 0 | 0.100 |

### Part 1: client latency by arm (µs, p50 / p99 / p99.9)

| 93,200 | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| M | 709 / 2420 / 3516 | 708 / 2424 / 3460 | 710 / 2424 / 3452 |
| F | 633 / 2652 / 3980 | 634 / 2630 / 3870 | 634 / 2614 / 3850 |
| R | 637 / 2606 / 3840 | 635 / 2610 / 3844 | 636 / 2648 / 3984 |
| M1 | 616 / 2114 / 3162 | 614 / 2114 / 3218 | 611 / 2094 / 3118 |
| R1 | 569 / 2340 / 3572 | 570 / 2372 / 3682 | 567 / 2336 / 3634 |

| 139,800 | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| M | 878 / 2858 / 4112 | 876 / 2860 / 4086 | 878 / 2862 / 4064 |
| F | 738 / 3230 / 4664 | 739 / 3284 / 4844 | 741 / 3294 / 4860 |
| R | 725 / 3392 / 5016 | 725 / 3404 / 5048 | 724 / 3380 / 5004 |
| M1 | 771 / 2476 / 3656 | 768 / 2504 / 3724 | 768 / 2752 / 4156 |
| R1 | 675 / 3068 / 4836 | 671 / 3082 / 4668 | 671 / 3068 / 4684 |

### Part 1: the pairs the rule names

Change of the first arm against the second by round. `named`: the same direction in three of three rounds and a mean difference larger than the range of the three rounds of either arm; else `no difference shown`.

| 93,200 | Figure | Round 1 | Round 2 | Round 3 | Mean (µs) | Range of second / first (µs) | Test |
|---|---|---|---|---|---|---|---|
| F against M | p50 | -10.7% | -10.5% | -10.7% | -10.6% (-75) | 2 / 1 | named |
| F against M | p99 | +9.6% | +8.5% | +7.8% | +8.6% (+209) | 4 / 38 | named |
| F against M | p99.9 | +13.2% | +11.8% | +11.5% | +12.2% (+424) | 64 / 130 | named |
| R against M | p50 | -10.2% | -10.3% | -10.4% | -10.3% (-73) | 2 / 2 | named |
| R against M | p99 | +7.7% | +7.7% | +9.2% | +8.2% (+199) | 4 / 42 | named |
| R against M | p99.9 | +9.2% | +11.1% | +15.4% | +11.9% (+413) | 64 / 144 | named |
| R against F | p50 | +0.6% | +0.2% | +0.3% | +0.4% (+2) | 1 / 2 | named |
| R against F | p99 | -1.7% | -0.8% | +1.3% | -0.4% (-11) | 38 / 42 | no difference shown |
| R against F | p99.9 | -3.5% | -0.7% | +3.5% | -0.3% (-11) | 130 / 144 | no difference shown |
| M1 against M | p50 | -13.1% | -13.3% | -13.9% | -13.4% (-95) | 2 / 5 | named |
| M1 against M | p99 | -12.6% | -12.8% | -13.6% | -13.0% (-315) | 4 / 20 | named |
| M1 against M | p99.9 | -10.1% | -7.0% | -9.7% | -8.9% (-310) | 64 / 100 | named |
| R1 against R | p50 | -10.7% | -10.2% | -10.8% | -10.6% (-67) | 2 / 3 | named |
| R1 against R | p99 | -10.2% | -9.1% | -11.8% | -10.4% (-272) | 42 / 36 | named |
| R1 against R | p99.9 | -7.0% | -4.2% | -8.8% | -6.7% (-260) | 144 / 110 | named |
| R1 against M1 | p50 | -7.6% | -7.2% | -7.2% | -7.3% (-45) | 5 / 3 | named |
| R1 against M1 | p99 | +10.7% | +12.2% | +11.6% | +11.5% (+242) | 20 / 36 | named |
| R1 against M1 | p99.9 | +13.0% | +14.4% | +16.5% | +14.6% (+463) | 100 / 110 | named |
| R1 against M | p50 | -19.7% | -19.5% | -20.1% | -19.8% (-140) | 2 / 3 | named |
| R1 against M | p99 | -3.3% | -2.1% | -3.6% | -3.0% (-73) | 4 / 36 | named |
| R1 against M | p99.9 | +1.6% | +6.4% | +5.3% | +4.4% (+153) | 64 / 110 | named |

| 139,800 | Figure | Round 1 | Round 2 | Round 3 | Mean (µs) | Range of second / first (µs) | Test |
|---|---|---|---|---|---|---|---|
| F against M | p50 | -15.9% | -15.6% | -15.6% | -15.7% (-138) | 2 / 3 | named |
| F against M | p99 | +13.0% | +14.8% | +15.1% | +14.3% (+409) | 4 / 64 | named |
| F against M | p99.9 | +13.4% | +18.6% | +19.6% | +17.2% (+702) | 48 / 196 | named |
| R against M | p50 | -17.4% | -17.2% | -17.5% | -17.4% (-153) | 2 / 1 | named |
| R against M | p99 | +18.7% | +19.0% | +18.1% | +18.6% (+532) | 4 / 24 | named |
| R against M | p99.9 | +22.0% | +23.5% | +23.1% | +22.9% (+935) | 48 / 44 | named |
| R against F | p50 | -1.8% | -1.9% | -2.3% | -2.0% (-15) | 3 / 1 | named |
| R against F | p99 | +5.0% | +3.7% | +2.6% | +3.8% (+123) | 64 / 24 | named |
| R against F | p99.9 | +7.5% | +4.2% | +3.0% | +4.9% (+233) | 196 / 44 | named |
| M1 against M | p50 | -12.2% | -12.3% | -12.5% | -12.3% (-108) | 2 / 3 | named |
| M1 against M | p99 | -13.4% | -12.4% | -3.8% | -9.9% (-283) | 4 / 276 | named |
| M1 against M | p99.9 | -11.1% | -8.9% | +2.3% | -5.9% (-242) | 48 / 500 | no difference shown |
| R1 against R | p50 | -6.9% | -7.4% | -7.3% | -7.2% (-52) | 1 / 4 | named |
| R1 against R | p99 | -9.6% | -9.5% | -9.2% | -9.4% (-319) | 24 / 14 | named |
| R1 against R | p99.9 | -3.6% | -7.5% | -6.4% | -5.8% (-293) | 44 / 168 | named |
| R1 against M1 | p50 | -12.5% | -12.6% | -12.6% | -12.6% (-97) | 3 / 4 | named |
| R1 against M1 | p99 | +23.9% | +23.1% | +11.5% | +19.2% (+495) | 276 / 14 | named |
| R1 against M1 | p99.9 | +32.3% | +25.3% | +12.7% | +23.0% (+884) | 500 / 168 | named |
| R1 against M | p50 | -23.1% | -23.4% | -23.6% | -23.4% (-205) | 2 / 4 | named |
| R1 against M | p99 | +7.3% | +7.8% | +7.2% | +7.4% (+213) | 4 / 14 | named |
| R1 against M | p99.9 | +17.6% | +14.2% | +15.3% | +15.7% (+642) | 48 / 168 | named |

### Part 1: worker slices, run queue waits, lock wait (rounds 1 / 2 / 3)

Per second between the `stack second` lines at the ends of the window; slices per completed server session, waits and lane CPU in seconds a second.

| 93,200 | Worker slices | Worker rq wait | Lane rq wait | Lock wait | Lane CPU |
|---|---|---|---|---|---|
| M | 3.27 / 3.28 / 3.27 | 6.72 / 6.73 / 6.74 | 2.15 / 2.14 / 2.17 | 2.56 / 2.53 / 2.57 | 10.69 / 10.67 / 10.70 |
| F | 3.46 / 3.46 / 3.46 | 7.21 / 7.26 / 7.23 | 1.95 / 1.92 / 1.93 | 2.95 / 2.88 / 2.85 | 11.26 / 11.17 / 11.14 |
| R | 3.42 / 3.42 / 3.43 | 7.16 / 7.13 / 7.10 | 1.94 / 1.92 / 1.96 | 2.35 / 2.35 / 2.40 | 10.98 / 10.99 / 11.04 |
| M1 | 3.35 / 3.36 / 3.38 | 5.60 / 5.56 / 5.50 | 2.08 / 2.08 / 2.06 | 2.56 / 2.55 / 2.56 | 11.80 / 11.79 / 11.86 |
| R1 | 3.52 / 3.52 / 3.52 | 5.96 / 5.99 / 5.95 | 1.96 / 1.97 / 1.94 | 2.49 / 2.49 / 2.44 | 12.10 / 12.08 / 12.06 |

| 139,800 | Worker slices | Worker rq wait | Lane rq wait | Lock wait | Lane CPU |
|---|---|---|---|---|---|
| M | 2.61 / 2.61 / 2.61 | 7.71 / 7.75 / 7.75 | 2.52 / 2.51 / 2.52 | 5.08 / 5.08 / 5.09 | 11.00 / 11.01 / 10.99 |
| F | 3.14 / 3.13 / 3.10 | 8.23 / 8.22 / 8.29 | 2.34 / 2.38 / 2.37 | 6.65 / 6.64 / 6.65 | 11.68 / 11.66 / 11.66 |
| R | 3.11 / 3.12 / 3.13 | 8.16 / 8.14 / 8.14 | 2.40 / 2.44 / 2.41 | 5.78 / 5.75 / 5.82 | 11.54 / 11.51 / 11.53 |
| M1 | 2.77 / 2.79 / 2.97 | 6.54 / 6.53 / 6.15 | 2.60 / 2.61 / 2.79 | 5.13 / 5.18 / 5.36 | 11.89 / 11.90 / 11.89 |
| R1 | 3.38 / 3.36 / 3.42 | 6.85 / 6.88 / 6.75 | 2.59 / 2.56 / 2.57 | 5.98 / 5.89 / 5.85 | 12.29 / 12.30 / 12.30 |

### Part 2: 5,000 (µs)

| Arm | Round | Client p50 / p99 / p99.5 / p99.9 | Server p50 / p99 / p99.5 / p99.9 | Client sessions over 1 ms |
|---|---|---|---|---|
| M | 1 | 507 / 878 / 1034 / 1505 | 290 / 620 / 684 / 965 | 0.570% |
| M | 2 | 506 / 879 / 1035 / 1595 | 290 / 618 / 685 / 974 | 0.577% |
| M | 3 | 507 / 877 / 1028 / 1612 | 290 / 618 / 685 / 977 | 0.557% |
| R | 1 | 504 / 887 / 1056 / 1612 | 289 / 626 / 703 / 1037 | 0.604% |
| R | 2 | 502 / 864 / 1006 / 1463 | 288 / 623 / 694 / 987 | 0.516% |
| R | 3 | 504 / 872 / 1010 / 1406 | 289 / 627 / 697 / 967 | 0.523% |
| M1 | 1 | 334 / 971 / 1201 / 2708 | 216 / 542 / 763 / 1210 | 0.900% |
| M1 | 2 | 333 / 930 / 1141 / 2288 | 216 / 514 / 658 / 1041 | 0.777% |
| M1 | 3 | 332 / 889 / 1089 / 2278 | 215 / 503 / 609 / 981 | 0.679% |
| R1 | 1 | 331 / 928 / 1139 / 2023 | 216 / 557 / 780 / 1097 | 0.784% |
| R1 | 2 | 332 / 909 / 1114 / 1897 | 215 / 542 / 753 / 1066 | 0.717% |
| R1 | 3 | 332 / 901 / 1101 / 2110 | 216 / 523 / 698 / 1066 | 0.695% |

Server sessions per 100,000 in steps of 50 µs (the column is the start):

| Run | 500 | 550 | 600 | 650 | 700 | 750 | 800 | 850 | 900 | 950 | 1000 | 1050 | 1100 | 1150 | 1200 | 1250 | 1300 | 1350 | 1400 | 1450 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| M r1 | 2594 | 1325 | 618 | 254 | 120 | 84 | 53 | 44 | 32 | 26 | 21 | 15 | 10 | 7 | 3 | 4 | 2 | 1 | 1 | 0 |
| M r2 | 2591 | 1291 | 588 | 250 | 123 | 74 | 58 | 42 | 31 | 29 | 21 | 15 | 10 | 6 | 5 | 3 | 2 | 1 | 1 | 1 |
| M r3 | 2596 | 1277 | 580 | 240 | 138 | 78 | 46 | 44 | 30 | 25 | 19 | 16 | 11 | 5 | 5 | 3 | 1 | 1 | 1 | 1 |
| R r1 | 2498 | 1324 | 630 | 265 | 135 | 82 | 60 | 49 | 41 | 31 | 20 | 19 | 12 | 9 | 6 | 5 | 2 | 2 | 2 | 2 |
| R r2 | 2495 | 1268 | 605 | 267 | 132 | 83 | 55 | 48 | 35 | 28 | 22 | 15 | 10 | 7 | 4 | 3 | 4 | 1 | 2 | 1 |
| R r3 | 2595 | 1360 | 633 | 275 | 142 | 83 | 65 | 47 | 42 | 31 | 21 | 18 | 11 | 7 | 4 | 3 | 2 | 2 | 2 | 0 |
| M1 r1 | 407 | 162 | 114 | 87 | 73 | 73 | 69 | 69 | 70 | 54 | 38 | 23 | 13 | 11 | 7 | 4 | 3 | 3 | 2 | 3 |
| M1 r2 | 383 | 151 | 99 | 81 | 60 | 59 | 51 | 50 | 52 | 41 | 27 | 17 | 11 | 10 | 6 | 4 | 3 | 1 | 1 | 2 |
| M1 r3 | 392 | 131 | 88 | 80 | 58 | 48 | 45 | 39 | 40 | 30 | 20 | 13 | 6 | 4 | 3 | 3 | 2 | 1 | 1 | 1 |
| R1 r1 | 395 | 169 | 121 | 99 | 93 | 81 | 78 | 80 | 76 | 65 | 44 | 26 | 15 | 10 | 6 | 5 | 3 | 2 | 4 | 2 |
| R1 r2 | 385 | 163 | 113 | 100 | 83 | 74 | 71 | 84 | 68 | 59 | 38 | 23 | 13 | 7 | 7 | 5 | 4 | 2 | 3 | 3 |
| R1 r3 | 372 | 151 | 101 | 87 | 69 | 71 | 56 | 61 | 58 | 44 | 33 | 21 | 14 | 5 | 3 | 3 | 2 | 2 | 2 | 1 |

Per second of the window (every second is in `seconds.tsv.gz`, with its steal ticks):

| Run | Over 1 ms, median second | max | Over 2 ms, median second | max | Steal ticks | Seconds with 20 or more over 2 ms | of them with steal | Other seconds with steal |
|---|---|---|---|---|---|---|---|---|
| p2-r1-5000-M | 25 | 80 | 0 | 37 | 39 | 2 | 2 | 15 |
| p2-r2-5000-M | 26 | 81 | 0 | 42 | 50 | 5 | 5 | 12 |
| p2-r3-5000-M | 23 | 71 | 1 | 41 | 49 | 4 | 4 | 14 |
| p2-r1-5000-R | 27 | 112 | 1 | 62 | 54 | 5 | 4 | 12 |
| p2-r2-5000-R | 24 | 109 | 0 | 64 | 47 | 2 | 2 | 14 |
| p2-r3-5000-R | 25 | 60 | 0 | 19 | 32 | 0 | 0 | 13 |
| p2-r1-5000-M1 | 32 | 321 | 1 | 195 | 118 | 7 | 7 | 11 |
| p2-r2-5000-M1 | 26 | 299 | 0 | 165 | 117 | 8 | 7 | 11 |
| p2-r3-5000-M1 | 21 | 269 | 0 | 138 | 113 | 7 | 7 | 12 |
| p2-r1-5000-R1 | 30 | 222 | 0 | 130 | 112 | 6 | 6 | 14 |
| p2-r2-5000-R1 | 30 | 210 | 0 | 103 | 105 | 4 | 4 | 13 |
| p2-r3-5000-R1 | 27 | 243 | 0 | 152 | 107 | 6 | 5 | 11 |

The seconds with 20 or more sessions over 2 ms:

| Run | Second | Over 1 ms | Over 2 ms | Steal ticks |
|---|---|---|---|---|
| p2-r1-5000-M | 43 | 80 | 37 | 4 |
| p2-r1-5000-M | 99 | 77 | 31 | 4 |
| p2-r2-5000-M | 29 | 81 | 42 | 2 |
| p2-r2-5000-M | 30 | 73 | 23 | 7 |
| p2-r2-5000-M | 69 | 54 | 24 | 3 |
| p2-r2-5000-M | 86 | 73 | 26 | 4 |
| p2-r2-5000-M | 107 | 62 | 21 | 4 |
| p2-r3-5000-M | 30 | 67 | 32 | 2 |
| p2-r3-5000-M | 49 | 49 | 23 | 3 |
| p2-r3-5000-M | 87 | 70 | 41 | 3 |
| p2-r3-5000-M | 88 | 71 | 25 | 6 |
| p2-r1-5000-R | 32 | 112 | 62 | 10 |
| p2-r1-5000-R | 33 | 83 | 33 | 0 |
| p2-r1-5000-R | 52 | 61 | 25 | 4 |
| p2-r1-5000-R | 89 | 51 | 23 | 4 |
| p2-r1-5000-R | 90 | 71 | 29 | 6 |
| p2-r2-5000-R | 38 | 109 | 64 | 5 |
| p2-r2-5000-R | 59 | 55 | 21 | 5 |
| p2-r1-5000-M1 | 21 | 220 | 114 | 7 |
| p2-r1-5000-M1 | 22 | 164 | 79 | 17 |
| p2-r1-5000-M1 | 39 | 320 | 153 | 9 |
| p2-r1-5000-M1 | 59 | 99 | 30 | 5 |
| p2-r1-5000-M1 | 78 | 321 | 195 | 6 |
| p2-r1-5000-M1 | 79 | 131 | 65 | 16 |
| p2-r1-5000-M1 | 98 | 126 | 46 | 8 |
| p2-r2-5000-M1 | 29 | 74 | 21 | 7 |
| p2-r2-5000-M1 | 48 | 147 | 54 | 7 |
| p2-r2-5000-M1 | 68 | 242 | 118 | 20 |
| p2-r2-5000-M1 | 69 | 94 | 40 | 0 |
| p2-r2-5000-M1 | 86 | 178 | 88 | 16 |
| p2-r2-5000-M1 | 87 | 72 | 24 | 2 |
| p2-r2-5000-M1 | 106 | 299 | 165 | 7 |
| p2-r2-5000-M1 | 107 | 91 | 40 | 21 |
| p2-r3-5000-M1 | 30 | 213 | 106 | 13 |
| p2-r3-5000-M1 | 49 | 220 | 78 | 6 |
| p2-r3-5000-M1 | 50 | 61 | 23 | 13 |
| p2-r3-5000-M1 | 69 | 269 | 138 | 5 |
| p2-r3-5000-M1 | 86 | 146 | 70 | 5 |
| p2-r3-5000-M1 | 87 | 65 | 21 | 9 |
| p2-r3-5000-M1 | 105 | 267 | 100 | 17 |
| p2-r1-5000-R1 | 32 | 91 | 31 | 8 |
| p2-r1-5000-R1 | 50 | 161 | 36 | 8 |
| p2-r1-5000-R1 | 70 | 194 | 91 | 15 |
| p2-r1-5000-R1 | 89 | 173 | 72 | 10 |
| p2-r1-5000-R1 | 109 | 222 | 130 | 6 |
| p2-r1-5000-R1 | 110 | 81 | 33 | 16 |
| p2-r2-5000-R1 | 21 | 91 | 29 | 13 |
| p2-r2-5000-R1 | 40 | 210 | 103 | 15 |
| p2-r2-5000-R1 | 79 | 133 | 60 | 11 |
| p2-r2-5000-R1 | 98 | 196 | 85 | 6 |
| p2-r3-5000-R1 | 39 | 185 | 85 | 7 |
| p2-r3-5000-R1 | 59 | 165 | 67 | 10 |
| p2-r3-5000-R1 | 79 | 243 | 152 | 21 |
| p2-r3-5000-R1 | 80 | 78 | 27 | 1 |
| p2-r3-5000-R1 | 98 | 181 | 97 | 21 |
| p2-r3-5000-R1 | 99 | 71 | 28 | 0 |

### (c): share of client sessions over 1 ms with slack 1 less without

| Difference (points) | Round 1 | Round 2 | Round 3 | Range |
|---|---|---|---|---|
| M1 less M | +0.330 | +0.200 | +0.122 | 0.207 |
| R1 less R | +0.180 | +0.200 | +0.171 | 0.029 |

Client p99 of R1 against R at 5,000 (no second reading of TRN-45):
+4.6%, +5.2%, +3.3%

### Part 3: the traced runs (read within part 3 only)

| Run | Probes attached | trace.err | Client p50 / p99 / p99.9 | Client over 1 ms | Over 1 ms in the median second |
|---|---|---|---|---|---|
| r1-5000-R | 9 | `trace exit=0` | 510 / 876 / 1969 | 0.555% | 20 |
| r1-5000-R1 | 9 | `trace exit=0` | 338 / 824 / 1754 | 0.491% | 19 |
| r2-5000-R | 9 | `trace exit=0` | 509 / 867 / 1733 | 0.526% | 21 |
| r2-5000-R1 | 9 | `trace exit=0` | 338 / 854 / 2088 | 0.598% | 21 |
| r3-5000-R | 9 | `trace exit=0` | 508 / 858 / 1590 | 0.475% | 20 |
| r3-5000-R1 | 9 | `trace exit=0` | 335 / 811 / 1643 | 0.486% | 19 |

Server sessions per 100,000 in steps of 50 µs:

| Run | 500 | 550 | 600 | 650 | 700 | 750 | 800 | 850 | 900 | 950 | 1000 | 1050 | 1100 | 1150 | 1200 | 1250 | 1300 | 1350 | 1400 | 1450 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| r1-5000-R | 2598 | 1351 | 640 | 285 | 134 | 71 | 57 | 44 | 25 | 22 | 22 | 14 | 10 | 8 | 5 | 2 | 3 | 1 | 0 | 0 |
| r1-5000-R1 | 406 | 156 | 85 | 73 | 66 | 50 | 42 | 44 | 39 | 22 | 25 | 10 | 5 | 4 | 1 | 3 | 0 | 0 | 0 | 0 |
| r2-5000-R | 2662 | 1366 | 661 | 273 | 138 | 79 | 51 | 48 | 36 | 19 | 16 | 14 | 8 | 4 | 3 | 2 | 1 | 1 | 4 | 1 |
| r2-5000-R1 | 388 | 148 | 98 | 71 | 62 | 53 | 45 | 41 | 36 | 29 | 22 | 13 | 6 | 5 | 5 | 5 | 3 | 2 | 2 | 3 |
| r3-5000-R | 2608 | 1348 | 654 | 249 | 145 | 63 | 53 | 44 | 28 | 24 | 20 | 9 | 8 | 5 | 5 | 3 | 3 | 1 | 0 | 3 |
| r3-5000-R1 | 368 | 137 | 93 | 75 | 55 | 39 | 33 | 45 | 39 | 28 | 15 | 13 | 7 | 6 | 2 | 2 | 2 | 1 | 1 | 1 |

Late timers, events a second (total over 46 s), by class:

| Class | Bound | r1-5000-R | r1-5000-R1 | r2-5000-R | r2-5000-R1 | r3-5000-R | r3-5000-R1 |
|---|---|---|---|---|---|---|---|
| lane | all of them | 176860.5 | 416626.1 | 177088.6 | 416489.5 | 177059.0 | 417031.7 |
| lane | over 200 µs | 4.4 | 2.1 | 2.7 | 4.6 | 3.7 | 3.9 |
| lane | over 500 µs | 2.1 | 1.4 | 1.4 | 2.8 | 1.7 | 1.7 |
| lane | over 900 µs | 1.0 | 0.7 | 0.7 | 1.5 | 0.7 | 0.7 |
| worker even | all of them | 3516.2 | 3683.6 | 3518.3 | 3685.4 | 3517.4 | 3687.3 |
| worker even | over 200 µs | 1.6 | 3.0 | 1.5 | 4.0 | 1.3 | 3.6 |
| worker even | over 500 µs | 0.9 | 1.1 | 0.8 | 1.8 | 0.6 | 1.2 |
| worker even | over 900 µs | 0.6 | 0.6 | 0.5 | 1.0 | 0.3 | 0.6 |
| worker odd | all of them | 89.4 | 97.5 | 89.2 | 95.7 | 91.2 | 95.9 |
| worker odd | over 200 µs | 0.0 | 0.1 | 0.0 | 0.2 | 0.0 | 0.1 |
| worker odd | over 500 µs | 0.0 | 0.1 | 0.0 | 0.1 | 0.0 | 0.1 |
| worker odd | over 900 µs | 0.0 | 0.1 | 0.0 | 0.1 | 0.0 | 0.0 |
| hub | all of them | 497.0 | 498.6 | 496.9 | 498.3 | 497.5 | 498.2 |
| hub | over 200 µs | 0.4 | 0.7 | 0.5 | 0.9 | 0.3 | 0.9 |
| hub | over 500 µs | 0.2 | 0.2 | 0.2 | 0.3 | 0.1 | 0.1 |
| hub | over 900 µs | 0.2 | 0.1 | 0.1 | 0.2 | 0.0 | 0.0 |
| other | all of them | 124.0 | 123.2 | 123.7 | 123.5 | 123.4 | 123.0 |
| other | over 200 µs | 0.2 | 0.0 | 0.0 | 0.1 | 0.1 | 0.0 |
| other | over 500 µs | 0.2 | 0.0 | 0.0 | 0.1 | 0.0 | 0.0 |
| other | over 900 µs | 0.1 | 0.0 | 0.0 | 0.1 | 0.0 | 0.0 |
| all | all of them | 181087.2 | 421029.0 | 181316.7 | 420892.4 | 181288.4 | 421436.0 |
| all | over 200 µs | 6.5 | 5.9 | 4.8 | 9.8 | 5.5 | 8.5 |
| all | over 500 µs | 3.5 | 2.7 | 2.5 | 5.2 | 2.3 | 3.1 |
| all | over 900 µs | 1.9 | 1.5 | 1.3 | 3.0 | 1.1 | 1.3 |

Late starts, events a second (total over 46 s), by class:

| Class | Bound | r1-5000-R | r1-5000-R1 | r2-5000-R | r2-5000-R1 | r3-5000-R | r3-5000-R1 |
|---|---|---|---|---|---|---|---|
| lane | all of them | 175635.8 | 415691.6 | 175905.7 | 415508.6 | 175838.3 | 416052.0 |
| lane | over 200 µs | 17.3 | 52.9 | 16.6 | 55.5 | 16.1 | 53.0 |
| lane | over 500 µs | 7.5 | 21.6 | 6.8 | 24.1 | 7.1 | 22.2 |
| lane | over 900 µs | 1.0 | 1.2 | 0.9 | 2.6 | 0.9 | 1.7 |
| worker even | all of them | 13482.9 | 14182.4 | 13548.3 | 14118.8 | 13489.6 | 14151.4 |
| worker even | over 200 µs | 48.5 | 60.6 | 46.3 | 60.9 | 44.2 | 57.1 |
| worker even | over 500 µs | 6.5 | 7.2 | 6.1 | 7.3 | 6.0 | 7.2 |
| worker even | over 900 µs | 1.0 | 0.7 | 0.9 | 0.8 | 0.9 | 1.0 |
| worker odd | all of them | 11626.0 | 12663.4 | 11636.8 | 12591.3 | 11632.8 | 12586.6 |
| worker odd | over 200 µs | 34.2 | 37.9 | 33.9 | 36.9 | 31.0 | 37.0 |
| worker odd | over 500 µs | 4.4 | 5.5 | 4.8 | 5.1 | 3.9 | 4.3 |
| worker odd | over 900 µs | 0.7 | 0.5 | 0.7 | 0.5 | 0.7 | 0.4 |
| hub | all of them | 497.9 | 499.6 | 497.9 | 499.3 | 498.1 | 499.3 |
| hub | over 200 µs | 0.3 | 1.7 | 0.3 | 1.8 | 0.2 | 1.8 |
| hub | over 500 µs | 0.1 | 0.7 | 0.1 | 0.6 | 0.1 | 0.8 |
| hub | over 900 µs | 0.0 | 0.0 | 0.0 | 0.1 | 0.0 | 0.0 |
| other | all of them | 119.8 | 119.9 | 119.8 | 119.8 | 119.9 | 119.9 |
| other | over 200 µs | 0.1 | 0.4 | 0.0 | 0.4 | 0.0 | 0.6 |
| other | over 500 µs | 0.0 | 0.2 | 0.0 | 0.2 | 0.0 | 0.3 |
| other | over 900 µs | 0.0 | 0.0 | 0.0 | 0.1 | 0.0 | 0.0 |
| all | all of them | 201362.3 | 443156.9 | 201708.5 | 442837.7 | 201578.7 | 443409.3 |
| all | over 200 µs | 100.4 | 153.6 | 97.1 | 155.6 | 91.5 | 149.5 |
| all | over 500 µs | 18.5 | 35.2 | 17.8 | 37.3 | 17.1 | 34.8 |
| all | over 900 µs | 2.8 | 2.5 | 2.5 | 4.0 | 2.5 | 3.1 |

Events over 500 µs in the median second of the 46:

| Kind | Class | r1-5000-R | r1-5000-R1 | r2-5000-R | r2-5000-R1 | r3-5000-R | r3-5000-R1 |
|---|---|---|---|---|---|---|---|
| late timer | lane | 0 | 0 | 0 | 0 | 0 | 0 |
| late timer | worker even | 0 | 0 | 0 | 0 | 0 | 0 |
| late timer | worker odd | 0 | 0 | 0 | 0 | 0 | 0 |
| late timer | hub | 0 | 0 | 0 | 0 | 0 | 0 |
| late timer | other | 0 | 0 | 0 | 0 | 0 | 0 |
| late timer | all | 0 | 0 | 0 | 0 | 0 | 0 |
| late start | lane | 6 | 21 | 6 | 22 | 6 | 21 |
| late start | worker even | 6 | 7 | 6 | 7 | 6 | 7 |
| late start | worker odd | 4 | 5 | 4 | 5 | 4 | 4 |
| late start | hub | 0 | 0 | 0 | 0 | 0 | 1 |
| late start | other | 0 | 0 | 0 | 0 | 0 | 0 |
| late start | all | 17 | 33 | 16 | 35 | 15.5 | 34.5 |

Late timers over 200 µs, a second by CPU (all classes together):

| CPU | r1-5000-R | r1-5000-R1 | r2-5000-R | r2-5000-R1 | r3-5000-R | r3-5000-R1 |
|---|---|---|---|---|---|---|
| 0 | 0.2 | 0.2 | 0.3 | 0.3 | 0.0 | 0.1 |
| 1 | 0.1 | 0.3 | 0.3 | 0.3 | 0.2 | 0.2 |
| 2 | 0.5 | 0.3 | 0.2 | 0.5 | 0.0 | 0.2 |
| 3 | 0.2 | 0.1 | 0.2 | 0.6 | 0.2 | 0.3 |
| 4 | 0.1 | 0.1 | 0.3 | 0.2 | 0.2 | 0.2 |
| 5 | 0.4 | 0.0 | 0.0 | 0.6 | 0.0 | 0.2 |
| 6 | 0.2 | 0.2 | 0.2 | 0.3 | 0.2 | 0.2 |
| 7 | 3.8 | 1.6 | 2.2 | 2.9 | 3.3 | 3.3 |
| 8 | 0.3 | 1.2 | 0.2 | 0.7 | 0.5 | 0.8 |
| 9 | 0.0 | 0.2 | 0.2 | 0.5 | 0.1 | 0.3 |
| 10 | 0.2 | 0.1 | 0.1 | 0.7 | 0.1 | 0.7 |
| 11 | 0.1 | 0.3 | 0.2 | 0.3 | 0.1 | 0.5 |
| 12 | 0.2 | 0.4 | 0.1 | 0.4 | 0.1 | 0.4 |
| 13 | 0.1 | 0.2 | 0.1 | 0.6 | 0.1 | 0.4 |
| 14 | 0.2 | 0.6 | 0.2 | 0.6 | 0.2 | 0.6 |
| 15 | 0.0 | 0.1 | 0.0 | 0.3 | 0.1 | 0.2 |

Late starts over 200 µs, a second by CPU (all classes together):

| CPU | r1-5000-R | r1-5000-R1 | r2-5000-R | r2-5000-R1 | r3-5000-R | r3-5000-R1 |
|---|---|---|---|---|---|---|
| 0 | 6.0 | 5.9 | 5.4 | 6.8 | 4.8 | 6.4 |
| 1 | 5.0 | 6.5 | 5.0 | 6.3 | 4.8 | 6.6 |
| 2 | 6.0 | 6.0 | 5.3 | 6.5 | 4.1 | 6.6 |
| 3 | 5.4 | 7.0 | 5.1 | 6.3 | 4.8 | 6.2 |
| 4 | 5.0 | 6.0 | 5.5 | 6.2 | 4.6 | 6.2 |
| 5 | 6.0 | 6.2 | 5.2 | 7.4 | 5.3 | 7.1 |
| 6 | 4.8 | 6.3 | 4.6 | 7.1 | 4.9 | 6.2 |
| 7 | 6.4 | 6.7 | 5.3 | 6.7 | 5.5 | 6.5 |
| 8 | 8.0 | 16.8 | 7.4 | 15.5 | 7.5 | 14.8 |
| 9 | 6.0 | 11.3 | 6.8 | 11.8 | 6.1 | 11.0 |
| 10 | 7.2 | 13.0 | 6.7 | 13.5 | 6.8 | 12.8 |
| 11 | 6.4 | 11.7 | 6.3 | 11.1 | 5.7 | 11.0 |
| 12 | 7.3 | 12.5 | 7.6 | 12.5 | 7.1 | 12.6 |
| 13 | 6.4 | 11.8 | 6.4 | 12.0 | 5.8 | 10.8 |
| 14 | 8.1 | 14.8 | 8.0 | 15.3 | 7.7 | 14.3 |
| 15 | 6.4 | 11.2 | 6.3 | 10.4 | 6.1 | 10.3 |

Late starts over 200 µs a second, by the class of the late thread and by what the CPU switched away from to start it:

| Late thread | On the CPU before | r1-5000-R | r1-5000-R1 | r2-5000-R | r2-5000-R1 | r3-5000-R | r3-5000-R1 |
|---|---|---|---|---|---|---|---|
| hub | idle | 0.3 | 1.6 | 0.2 | 1.5 | 0.2 | 1.6 |
| hub | other | 0.0 | 0.2 | 0.0 | 0.2 | 0.0 | 0.2 |
| lane | idle | 14.1 | 47.4 | 14.0 | 48.8 | 13.7 | 46.6 |
| lane | lane | 0.9 | 0.5 | 0.6 | 0.7 | 0.5 | 0.8 |
| lane | other | 2.0 | 4.9 | 1.8 | 5.8 | 1.9 | 5.4 |
| lane | worker even | 0.3 | 0.2 | 0.2 | 0.2 | 0.0 | 0.2 |
| lane | worker odd | 0.1 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| other | idle | 0.1 | 0.4 | 0.0 | 0.4 | 0.0 | 0.6 |
| worker even | idle | 0.7 | 0.9 | 0.6 | 0.8 | 0.5 | 0.9 |
| worker even | lane | 40.8 | 52.7 | 38.9 | 52.4 | 37.5 | 48.9 |
| worker even | other | 5.5 | 5.2 | 4.9 | 5.6 | 4.8 | 5.6 |
| worker even | worker odd | 1.6 | 1.8 | 1.9 | 2.0 | 1.4 | 1.8 |
| worker odd | idle | 0.5 | 0.5 | 0.4 | 0.5 | 0.3 | 0.5 |
| worker odd | lane | 22.4 | 23.7 | 22.2 | 23.1 | 20.6 | 23.7 |
| worker odd | other | 2.6 | 2.7 | 2.9 | 2.5 | 2.2 | 2.6 |
| worker odd | worker even | 8.7 | 11.0 | 8.4 | 10.9 | 7.8 | 10.2 |

Rows under 0.1 a second in every run are left out.

### (d): S and E by traced pair

| R1 less R, median second | Pair 1 | Pair 2 | Pair 3 |
|---|---|---|---|
| S of part 3 (sessions over 1 ms) | -1 | 0 | -1 |
| S of part 2, same round | 3 | 6 | 2 |
| E, late timer, all | 0 | 0 | 0 |
| E, late timer, lane | 0 | 0 | 0 |
| E, late timer, worker even | 0 | 0 | 0 |
| E, late timer, worker odd | 0 | 0 | 0 |
| E, late timer, hub | 0 | 0 | 0 |
| E, late timer, other | 0 | 0 | 0 |
| E, late start, all | 16 | 19 | 19 |
| E, late start, lane | 15 | 16 | 15 |
| E, late start, worker even | 1 | 1 | 1 |
| E, late start, worker odd | 1 | 1 | 0 |
| E, late start, hub | 0 | 0 | 1 |
| E, late start, other | 0 | 0 | 0 |

