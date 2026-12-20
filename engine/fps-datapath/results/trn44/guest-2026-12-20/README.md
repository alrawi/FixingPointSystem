# TRN-44: main against the slack flag with no flag (M, P) and slack 0 against 1 (P, S), on the guest, 2026-12-20

**Provisional until the raw files land, and returned to the vetting agent** (acceptance 3): M lies outside the range of the three rounds of P at two levels, by 1 µs and 2 µs (below). The raw files are on the guest; `SHA256SUMS` will hold the SHA-256 of every raw file as written (the SHA-256 of that list is `1d932ec13e80930c818a40a2184b77d5c8ee3adb7f555f1f666d900c51b20adc`).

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

## Reading (figures, not a bar)

- **No flag changes nothing measurable.** M and P agree within 0 to 2 µs on the client p50 at every level and lie inside each other's spread on the client p99, except that M is 2 µs below the lowest p99 of P at 62,100 and 1 µs above the highest p50 of P at 93,200. These differences are smaller than the spread between rounds of P itself (p99 at 93,200 runs from 2,408 to 2,724). By acceptance 3 the package returns to the vetting agent before it closes.
- **Slack 1 against 0 at 16 vCPUs on the E810 ports.** The client p50 of S is 34% lower at 5,000, 25% at 18,600, 13% at 46,600, 9% at 62,100, 13 to 14% at 93,200 and 12 to 14% at 139,800 in every round. The client p99 of S is lower at every level from 18,600 up (14% at 18,600; 1 to 4% at 46,600 and 62,100; 11 to 14% at 93,200 and 139,800) and mixed at 5,000 (+15.6%, +6.0%, -0.3%). The server p99 of S is lower at every level and round. This is the opposite of the client p99 rise that returned #812 on the virtio ports at 8 vCPUs (TRN-42, at 30,000). It is a reading of one session and no default changes; a change of the default is a later package with its rule written before its session (decision 2026-12-19T1000).
