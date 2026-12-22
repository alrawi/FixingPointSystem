# Bug #840: 8 lanes against the default of 16, on the guest at 16 vCPUs, 2026-12-20

The host test of issue #840 (directory `b840` on the guest) that the plan entry of TRN-46 rests on. It ran before TRN-46 and measures none of its code. Figures only, no bar. 8 lanes held 204,974 twice and 248,018 twice with 0 failed, 16 lanes fell in one of two runs at 204,974 and did not run at 248,018, and no run at 484,000 passed with either count.

## Raw files

- `raw/SHA256SUMS`: the SHA-256 of each of the 123 raw files as the runs wrote it. The SHA-256 of that list is `b491540e7af62a7e5e5ac803240f1f797c5c0454a4dc074c3a0a4208afa76582`.
- `raw/SHA256SUMS.published`: the same files as published, in the repository and in the archive (jsonl gzipped, MAC addresses replaced by `<removed>`). 20 of the 123 files differ from their line in `SHA256SUMS`, a gzipped jsonl being compared after decompression.
- `raw/b840/`: 103 files, which are every file of every run that is neither an agent log nor a jsonl histogram, and no jsonl histogram (the session has no run of clause (1)). Check them with `cd raw/b840 && sha256sum --ignore-missing -c ../SHA256SUMS.published`.
- `raw/ARCHIVES.sha256`: name, size and SHA-256 of the one archive of all raw files of this session, `b840.tgz` (14,593,741 bytes, `9b004b288b4d5699aa819c9476e0d53d6cf5bcde27e6526d1c82cd637e72edd8`). The archive is not committed; a release that holds it is the owner's (D13). Identical copies are on the guest and on the owner's laptop.
- `seconds.tsv.gz` (sessions succeeded on each side between each two snapshots, for every run without a committed jsonl) and `lines.txt.gz` (for every run the window boundary and last `stack second` and `stack lock lane` lines, the last `stack lane` and `datapath lane` lines, the settings line, the final totals, and one `extract:` line with the percentiles and counts read from the jsonl) are written by [`../extract.py`](../extract.py): `python3 -I ../extract.py tables <unpacked archive>/b840 <out>`.

## Session

- 19:16 to 19:30 UTC (first and last snapshot), fps-qa06 at 16 vCPUs, the two E810 ports, forced AF_XDP, 16 workers, `steal.sh` running. 10 runs, in the order of `raw/b840/exits.txt`. An exit code of 1 is a run that did not pass.
- One binary for both arms, sha256 `800034211f5ff01106b3ef5780796c10c5d95f88671830d591d6f209b0859a7c`: the one that TRN-44 ran as P and S (main at `ceced29b`, `../../trn44/guest-2026-12-20/README.md`). Arm `l16` has no flag, arm `l8` runs `--agent-flag lanes=8` (diagnostic).

| Arm | Lanes | Runs | Settings line (`stack settings`) |
|---|---|---|---|
| l16 | 16 | 4 | `lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0` |
| l8 | 8 | 6 | `lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 8 diagnostic 1` |

## Run checks

- Every `l16` run ran 16 lanes at the default settings and every `l8` run 8 lanes as a diagnostic. No run was void or run again.
- Steal: 0.015% of the vCPU time over the 829 samples of `steal.tsv` (200 steal ticks).
- 2 rate rows in the run summaries, 0 offer bound. The `l8` runs have no offer row, because the report leaves diagnostic runs out, and a concurrency run has none. By their `af_xdp.json` the client of each `l8` hold run started every planned session.

## How the figures are read

- Percentiles (µs) are the difference of the cumulative histograms at the two ends of the window, with the decoder of `../../trn41/guest-2026-12-13-s1/analyze.py`: seconds 15 to 58 of a 60 s run, 20 to 115 of a 120 s run, 20 to 595 of a 600 s run. A run with window `run` (concurrency, throughput, one worker, overload step) is read as a whole. In the concurrency rows the duration is that of a held session, so it is seconds long.
- Server count is the `sessions.succeeded` of the server side in the last snapshot. Lowest server second and the hold reading are those of `bench/qa06` (`server_seconds` in `af_xdp.json`), over the whole steady phase, so it can be lower than a lowest second inside the window. Steal is `steal_pct` of the run in `af_xdp.json`.
- Lane, hub, worker and lock figures of a windowed run are per second between the two `stack second` lines nearest the window's ends. "Lock wait, all callers" is `lock_wait_ns`; "Lock wait, session calls" is `lk_session_wait_ns`. Worker slices per session are `sworker_slices` plus `cworker_slices` over the client's completed sessions. Longest holds, depth, resets, drops and offers are those of the last line.

## Hold runs of 120 s

| Run | Offered per s | Achieved per s | Failed | Server seconds below 90% | Longest row of them | Lowest server second | Hub resets | SYNs dropped | Offer bound | Held |
|---|---|---|---|---|---|---|---|---|---|---|
| sr204974-l8-1 | 204,974 | 204,990 | 0.0% | 0 | 0 | 99.4% | 0 | 0 | no | yes |
| sr204974-l16-1 | 204,974 | 170,665 | 15.8% | 36 | 36 | 38.2% | 1,663,211 | 22,637,289 | no | **no** |
| sr248018-l8-1 | 248,018 | 248,059 | 0.0% | 0 | 0 | 99.5% | 0 | 0 | no | yes |
| sr204974-l8-2 | 204,974 | 204,991 | 0.0% | 0 | 0 | 99.5% | 0 | 0 | no | yes |
| sr204974-l16-2 | 204,974 | 204,986 | 0.0% | 0 | 0 | 99.2% | 0 | 0 | no | yes |
| sr248018-l8-2 | 248,018 | 248,058 | 0.0% | 0 | 0 | 99.6% | 0 | 0 | no | yes |

## Concurrency at 484,000

| Run | Level | Result | Failed | Peak held | Hub resets | SYNs dropped | Offers at full queue | Memory guard refused | KiB per side | Client failure reasons |
|---|---|---|---|---|---|---|---|---|---|---|
| conc484-l8-1 | 484,000 | **failed** | 5.84% | 484,000 | 30,018 | 22,490 | n/a | 0 | 15.5 | unexpected_reset 30,018 |
| conc484-l16-1 | 484,000 | **failed** | 20.81% | 484,000 | 127,192 | 56,232 | n/a | 0 | 14.8 | unexpected_reset 127,192 |
| conc484-l8-2 | 484,000 | **failed** | 24.18% | 484,000 | 154,376 | 392,373 | n/a | 0 | 15.8 | unexpected_reset 154,376 |
| conc484-l16-2 | 484,000 | **failed** | 37.46% | 484,000 | 289,917 | 466,569 | n/a | 0 | 15.2 | unexpected_reset 289,917 |

## Every run

| Run | Verdict | Window | Client / server per s | Client p50 / p99 / p99.9 | Server p50 / p99 / p99.9 | Server count | Failed | Lowest server second | Steal |
|---|---|---|---|---|---|---|---|---|---|
| conc484-l8-1 | fail | run | n/a | 13041664 / 13377536 / 13598720 | 13000704 / 13041664 / 13066240 | 484,000 | 5.84% | n/a | 0.1% |
| conc484-l16-1 | fail | run | n/a | 13033472 / 13721600 / 14401536 | 13000704 / 13049856 / 13066240 | 484,000 | 20.81% | n/a | 0.0% |
| sr204974-l8-1 | pass | 20..115 | 205,005 / 205,003 | 954 / 3960 / 5296 | 528 / 2704 / 4224 | 25,110,704 | 0.00% | 99.4% | 0.0% |
| sr204974-l16-1 | fail | 20..115 | 169,498 / 169,514 | 1503 / 5001216 / 6135808 | 571 / 153600 / 213120 | 21,145,240 | 15.79% | 38.2% | 0.0% |
| sr248018-l8-1 | pass | 20..115 | 248,044 / 248,043 | 1105 / 4348 / 6224 | 584 / 3058 / 4784 | 30,384,442 | 0.00% | 99.5% | 0.0% |
| conc484-l8-2 | fail | run | n/a | 13156352 / 15998976 / 15998976 | 13008896 / 13115392 / 13164544 | 484,000 | 24.18% | n/a | 0.0% |
| conc484-l16-2 | fail | run | n/a | 13058048 / 15998976 / 15998976 | 13000704 / 13066240 / 13090816 | 484,000 | 37.46% | n/a | 0.0% |
| sr204974-l8-2 | pass | 20..115 | 205,140 / 205,003 | 964 / 4072 / 5728 | 532 / 2870 / 4296 | 25,110,704 | 0.00% | 99.5% | 0.0% |
| sr204974-l16-2 | pass | 20..115 | 205,003 / 205,004 | 1140 / 3742 / 5260 | 501 / 2564 / 3958 | 25,110,704 | 0.00% | 99.2% | 0.0% |
| sr248018-l8-2 | pass | 20..115 | 248,046 / 248,044 | 1109 / 4360 / 6168 | 585 / 3036 / 4720 | 30,384,442 | 0.00% | 99.6% | 0.0% |

## Lane, worker, hub and lock figures: windowed runs

| Run | Lanes | Lane CPU (vCPU) | Lane run queue wait (s/s) | Lock wait, all callers (s/s) | Lock wait, session calls (s/s) | Pass lock wait / hold (s/s) | Longest pass hold / pass, whole run (µs) | Worker slices per session | Worker run queue wait (s/s) | Hub busy | Hub depth max | Hub resets at full queue | SYNs dropped | Offers at full queue |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| sr204974-l8-1 | 8 | 6.25 | 1.46 | 10.12 | 6.89 | 0.07 / 2.48 | 618 / 52,294 | 2.82 | 4.82 | 0.94 | 53 | 0 | 0 | n/a |
| sr204974-l16-1 | 16 | 10.35 | 3.11 | 7.19 | 4.47 | 0.31 / 3.16 | 14676 / 125,906 | 1.89 | 7.08 | 0.96 | 1,024 | 1,663,211 | 22,637,289 | n/a |
| sr248018-l8-1 | 8 | 6.10 | 1.61 | 12.24 | 8.34 | 0.09 / 2.84 | 673 / 49,152 | 2.19 | 5.10 | 0.98 | 70 | 0 | 0 | n/a |
| sr204974-l8-2 | 8 | 6.25 | 1.45 | 10.27 | 6.99 | 0.08 / 2.49 | 607 / 45,817 | 2.76 | 5.03 | 0.94 | 52 | 0 | 0 | n/a |
| sr204974-l16-2 | 16 | 10.83 | 3.02 | 7.74 | 4.90 | 0.24 / 3.17 | 1742 / 13,803 | 1.91 | 8.09 | 0.94 | 59 | 0 | 0 | n/a |
| sr248018-l8-2 | 8 | 6.09 | 1.61 | 12.27 | 8.36 | 0.09 / 2.83 | 1342 / 52,914 | 2.19 | 5.11 | 0.98 | 62 | 0 | 0 | n/a |

## Lane, worker, hub and lock figures: runs read as a whole (totals of the run)

| Run | Lanes | Lane CPU (s) | Lane run queue wait (s) | Lock wait, all callers (s) | Lock wait, session calls (s) | Pass lock wait / hold (s) | Longest pass hold / pass (µs) | Worker slices per session | Hub busy (s) | Hub depth max | Hub resets at full queue | SYNs dropped | Sessions handed over | Offers at full queue |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| conc484-l8-1 | 8 | 30.0 | 8.3 | 49.3 | 29.3 | 2.8 / 10.4 | 579 / 42,383 | 2.13 | 3.2 | 0 | 30,018 | 22,490 | n/a | n/a |
| conc484-l16-1 | 16 | 55.2 | 22.7 | 21.9 | 12.6 | 2.0 / 13.4 | 1077 / 22,479 | 1.22 | 3.5 | 0 | 127,192 | 56,232 | n/a | n/a |
| conc484-l8-2 | 8 | 40.7 | 6.3 | 46.7 | 29.3 | 2.6 / 11.7 | 3738 / 40,492 | 1.29 | 3.8 | 0 | 154,376 | 392,373 | n/a | n/a |
| conc484-l16-2 | 16 | 73.3 | 19.8 | 26.2 | 15.4 | 2.5 / 16.1 | 1857 / 28,794 | 2.34 | 4.5 | 0 | 289,917 | 466,569 | n/a | n/a |

This binary is from before TRN-46, so it prints no `accept_handed` or `accept_full`.
