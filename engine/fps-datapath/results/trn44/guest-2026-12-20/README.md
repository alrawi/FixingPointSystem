# TRN-44: main against the slack flag with no flag (M, P) and slack 0 against 1 (P, S), on the guest, 2026-12-20

The package returned to the vetting agent under acceptance 3 (M outside the range of P at two levels by one and two histogram buckets); the vetting found no difference (log 2026-12-20T2030). The raw files are under `raw/trn44/` (MAC addresses replaced by `<removed>`, which changes 87 of the 523 files; jsonl gzipped), with `raw/SHA256SUMS` (the SHA-256 of every file as the runs wrote it; the SHA-256 of that list is `1d932ec13e80930c818a40a2184b77d5c8ee3adb7f555f1f666d900c51b20adc`), `raw/analyze.out` and `raw/counts.out`.

## Session

- 17:53 to 19:14 UTC, fps-qa06 at **16 vCPU** (vCPUs 0-7 on the host's P-cores, 8-15 on E-cores), 128 GiB, the two **E810 ports** (ice, 16 combined queues, 10G through the switch, `--client-if enp8s0np0 --server-if enp9s0np1`), forced AF_XDP, 16 workers, `--max-extensions 0`, steal.sh running, no build during the runs. The agent holds promiscuous mode itself (#828): both ports showed flags 0x1003 at the start.
- M = `fps-agent` at main `cfaadc75` (the parent of the merge of #842), sha256 `f173878090cc213669517dc83e9484bb795506268d1bc99e85cf6bf5f58f453c`. P and S = one binary at the merge commit `ceced29b`, sha256 `800034211f5ff01106b3ef5780796c10c5d95f88671830d591d6f209b0859a7c`; P has no flag, S runs `--agent-flag lane-timer-slack-ns=1` (diagnostic, AGT-32; no cell of QA-06).
- A discarded run of 60 s at 93,200 with P first; then three rounds of 60 s at 5,000, 18,600, 46,600, 62,100, 93,200 and 139,800 (5,000 and 10, 25, a third, 50 and 75% of the 186,340/s that session B held), levels interleaved by round; round 1 P, S; round 2 S, P, M; round 3 P, S. 43 runs, all exit 0 and passed; 0 failed sessions in every run; the server count of every run within 0.01% of offered except 5,000 (4,970, 99.4%); lowest server second at least 96.5% of offered (5,000) and 98.8% elsewhere.
- Figures over seconds 15 to 58 of the jsonl with `../../trn41/guest-2026-12-13-s1/analyze.py` (`raw/analyze.out`, counts in `raw/counts.out`); durations in µs.

## Client latency by run

| Level | Round | P client p50/p99/p99.9 | S client p50/p99/p99.9 | S vs P p50 / p99 | M client p50/p99/p99.9 (round 2) |
|---|---|---|---|---|---|
| 5,000 | 1 | 509 / 892 / 1493 | 334 / 1031 / 2802 | -34.4% / +15.6% |  |
| 5,000 | 2 | 507 / 904 / 2510 | 334 / 958 / 2576 | -34.1% / +6.0% | 508 / 889 / 1751 |
| 5,000 | 3 | 507 / 861 / 1620 | 331 / 858 / 2388 | -34.7% / -0.3% |  |
| 18,600 | 1 | 501 / 1102 / 1566 | 374 / 947 / 1349 | -25.3% / -14.1% |  |
| 18,600 | 2 | 501 / 1103 / 1493 | 374 / 947 / 1341 | -25.3% / -14.1% | 502 / 1103 / 1495 |
| 18,600 | 3 | 502 / 1103 / 1516 | 375 / 957 / 1541 | -25.3% / -13.2% |  |
| 46,600 | 1 | 544 / 1600 / 2478 | 476 / 1538 / 2192 | -12.5% / -3.9% |  |
| 46,600 | 2 | 544 / 1592 / 2246 | 476 / 1554 / 2282 | -12.5% / -2.4% | 545 / 1599 / 2266 |
| 46,600 | 3 | 545 / 1612 / 2440 | 476 / 1566 / 2264 | -12.7% / -2.9% |  |
| 62,100 | 1 | 590 / 1909 / 2712 | 538 / 1883 / 2728 | -8.8% / -1.4% |  |
| 62,100 | 2 | 591 / 1906 / 2698 | 540 / 1887 / 2756 | -8.6% / -1.0% | 591 / 1904 / 2700 |
| 62,100 | 3 | 590 / 1918 / 2720 | 539 / 1900 / 2834 | -8.6% / -0.9% |  |
| 93,200 | 1 | 707 / 2408 / 3434 | 616 / 2130 / 3406 | -12.9% / -11.5% |  |
| 93,200 | 2 | 720 / 2724 / 3914 | 618 / 2328 / 3650 | -14.2% / -14.5% | 721 / 2688 / 3882 |
| 93,200 | 3 | 711 / 2432 / 3436 | 611 / 2096 / 3106 | -14.1% / -13.8% |  |
| 139,800 | 1 | 880 / 2854 / 4028 | 771 / 2462 / 3702 | -12.4% / -13.7% |  |
| 139,800 | 2 | 880 / 2974 / 4212 | 758 / 2642 / 3990 | -13.9% / -11.2% | 877 / 2918 / 4184 |
| 139,800 | 3 | 876 / 2872 / 4096 | 768 / 2558 / 3812 | -12.3% / -10.9% |  |

M against the range of the three rounds of P (client p50; client p99):
- 5,000: p50 M 508, P 507 to 509 (inside); p99 M 889, P 861 to 904 (inside)
- 18,600: p50 M 502, P 501 to 502 (inside); p99 M 1103, P 1102 to 1103 (inside)
- 46,600: p50 M 545, P 544 to 545 (inside); p99 M 1599, P 1592 to 1612 (inside)
- 62,100: p50 M 591, P 590 to 591 (inside); p99 M 1904, P 1906 to 1918 (2 µs below)
- 93,200: p50 M 721, P 707 to 720 (1 µs above); p99 M 2688, P 2408 to 2724 (inside)
- 139,800: p50 M 877, P 876 to 880 (inside); p99 M 2918, P 2854 to 2974 (inside)

## Server latency (p50 / p99) by run

| Level | P r1 / r2 / r3 | S r1 / r2 / r3 | M (r2) |
|---|---|---|---|
| 5,000 | 292/625 · 289/620 · 291/616 | 214/543 · 216/534 · 216/503 | 292/625 |
| 18,600 | 302/836 · 302/842 · 302/839 | 243/740 · 243/747 · 244/743 | 302/835 |
| 46,600 | 327/1252 · 327/1253 · 327/1259 | 286/1190 · 286/1197 · 286/1204 | 328/1254 |
| 62,100 | 344/1485 · 345/1487 · 344/1497 | 308/1439 · 309/1441 · 308/1442 | 344/1485 |
| 93,200 | 381/1838 · 386/2054 · 383/1860 | 332/1585 · 335/1710 · 330/1563 | 385/2022 |
| 139,800 | 428/2086 · 430/2172 · 429/2090 | 381/1792 · 387/1916 · 385/1853 | 428/2128 |

The server count of every run is in `raw/counts.out`: 4,970 at 5,000 in all 7 runs, and within 0.01% of offered at every other level (for example 139,900 to 139,903 at 139,800).

## Settings, slack read back and measured sleep (N2)

- Settings line: P `lane_timer_slack_ns 0 ... diagnostic 0`; S `lane_timer_slack_ns 1 ... diagnostic 1`; M (before TRN-44) carries no slack field, `diagnostic 0`.
- Slack read back: every lane of every P run reads back 50,000 ns (the inherited slack); every lane of every S run reads back 1. M has no read back.
- Measured sleep per sleep (all lanes, `sleep_ns / sleeps`, range over the three rounds): P 80.2 µs at 5,000, 79.2 at 18,600, 81.7 to 81.9 at 46,600, 85.5 to 85.6 at 62,100, 90.2 to 91.9 at 93,200, 90.3 to 90.8 at 139,800; S 32.8, 33.1 to 33.2, 36.0 to 36.1, 38.4 to 38.5, 37.1 to 37.5 and 38.0 to 38.4 µs. The sleep asked for is 30 µs.

## Cost: lanes and hub (N3; per second, range over the rounds; M one run)

| Level | Passes (M / P / S) | Lane CPU in vCPU (M / P / S) | Lane sleeps in the whole run (P / S) | Hub busy (M / P / S) |
|---|---|---|---|---|
| 5,000 | 3.71M / 3.70–3.71M / 4.24M | 2.27 / 2.28–2.29 / 3.12–3.13 | 11.5M / 27.6M | 0.02 / 0.02 / 0.02 |
| 18,600 | 7.46M / 7.46–7.47M / 8.95M | 5.48 / 5.47–5.48 / 6.59 | 9.0M / 20.2M | 0.06 / 0.06 / 0.06 |
| 46,600 | 8.20M / 8.15–8.22M / 10.42–10.44M | 9.00 / 9.00–9.08 / 10.05–10.08 | 5.5M–5.6M / 10.8M–10.9M | 0.18 / 0.18–0.19 / 0.19 |
| 62,100 | 7.34M / 7.35–7.38M / 9.40–9.41M | 10.00 / 9.93–9.99 / 10.81–10.83 | 4.2M–4.3M / 7.8M | 0.29 / 0.28 / 0.30–0.31 |
| 93,200 | 5.72M / 5.77–5.87M / 7.68–7.84M | 10.66 / 10.58–10.69 / 11.71–11.79 | 2.8M–2.9M / 5.1M | 0.54 / 0.53 / 0.56–0.57 |
| 139,800 | 4.93M / 4.92–5.01M / 5.82–6.13M | 11.06 / 11.00–11.03 / 11.89–11.92 | 2.2M / 3.4M–3.6M | 0.79 / 0.79–0.80 / 0.80–0.81 |

Slack 1 costs 0.8 to 1.1 vCPU of lane CPU across the 16 lanes at every level (the lanes sleep 1.6 to 2.4 times as often, for about 40% of the time each) and 0.01 to 0.03 of hub busy at the upper levels.

## Reading (figures, not a bar)

- **No flag reads as main** (vetting of 2026-12-20). Against the P of its own round (round 2, the run before it) M differs on the client p50 by +1, +1, +1, 0, +1 and -3 µs from 5,000 to 139,800 and on the client p99 by -15, 0, +7, -2, -36 and -56 µs (-1.9% to +0.4%), with no direction. M lies outside the range of the three rounds of P in 2 of 12 comparisons, by one and two histogram buckets (2 µs below on the p99 at 62,100, 1 µs above on the p50 at 93,200); the client p99 of P itself spreads 0.1 to 13.1% over its rounds, and round 2 at 93,200 was the high round of all three arms. The package returned to the vetting agent under acceptance 3, which found no difference (log 2026-12-20T2030).
- **Slack 1 against 0 at 16 vCPUs on the E810 ports.** The client p50 of S is 34% lower at 5,000, 25% at 18,600, 13% at 46,600, 9% at 62,100, 13 to 14% at 93,200 and 12 to 14% at 139,800 in every round. The client p99 of S is lower at every level from 18,600 up (14% at 18,600; 1 to 4% at 46,600 and 62,100; 11 to 14% at 93,200 and 139,800) and mixed at 5,000 (+15.6%, +6.0%, -0.3%). The server p99 of S is lower at every level and round (3 to 16%). At 5,000 the client p99.9 of S is 88%, 3% and 47% above P. This is the opposite of the client p99 rise that returned #812 on the virtio ports at 8 vCPUs (TRN-42, at 30,000). It is a reading of one session and no default changes; a change of the default is a later package with its rule written before its session (decision 2026-12-19T1000).
