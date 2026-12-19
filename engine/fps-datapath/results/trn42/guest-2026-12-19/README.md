# TRN-42: the lane timer slack of #812 under the owner's p99 trade, on the guest, 2026-12-19

**Returned** by the vetting of 2026-12-19 (`docs/wiki/log/2026-12-19T1000-decision-trn-42-returned.md`). #812 is closed without a merge at `f331ae73` (branch kept). No default changes.

**Provisional until the raw files land.** The raw files are on the guest. `SHA256SUMS` will hold the SHA-256 of every raw file as the runs wrote it (775 lines); the SHA-256 of that list is `7893672dc90d6dd47421f71d80e8396eb07ace1c8e70401bd9a98c2be8044698`. The committed copies will have MAC addresses replaced by `<removed>` and the jsonl gzipped.

## Session

- 07:09 to 09:10 UTC, fps-qa06, **8 vCPU, virtio ports eth1 and eth2** (the guest has had 16 vCPUs and 128 GiB since 09:14 UTC the same day; these are figures of a shape it no longer has).
- Forced AF_XDP, 8 workers, `--max-extensions 0`, `steal.sh` running (steal 0.0% in every run summary), a discarded run of 60 s at 90,000 first, no build during the runs.
- The E810 ports were set `promisc off` and `down` by the script before the first run; `raw/trn42/setup.txt` records `ip -br link` (both DOWN) and their sysfs flags (0x1002, no IFF_PROMISC) at the start.
- Three rounds (A B, B A, A B), levels interleaved by round: 60 s at 5,000, 15,000, 30,000, 45,000, 60,000 and 100,000, 120 s at 90,000. Then the ladder of B (3 x 60 s at 105,000, 115,000, 130,000 and 140,000), A three times at 140,000 because B missed that rung, and the throughput row twice (A B, A B).
- Figures over seconds 15 to 58 (60 s) and 20 to 115 (120 s) of the jsonl, by `../../trn41/guest-2026-12-13-s1/analyze.py` (output in `raw/analyze.out`); durations in µs.

| Arm | Commit | sha256 of `fps-agent` |
|---|---|---|
| A | main `a71c4bf7` | `aac053299f65fa6e81ccedd745372fb0e0a8d262523271bab99e5d0f4f14e064` |
| B | `f331ae73`, a merge of main `a71c4bf7` into the head of #812 `436e977f` (not a rebase); it differs from A by the 14 files of #812; lane timer slack 1 ns, no flag | `b0c936447ce46e4712e376f8438030d3dac2b5b9f6c3b1876d0de2a42ee09e88` |

The slack test of #812 (`cargo test -p fps-datapath --test timer_slack`, 4 tests) passes at `f331ae73` and does not compile at the commit before its change, as in step 4.

62 runs: all exit 0 except `lad1-140000-B` (exit 1).

## Per run: completed rate (client / server count over the window), client p50 / p99 / p99.9, server p50 / p99 / p99.9, lowest server second (share of offered)

| Run | Client/s | Server/s | Client p50 / p99 / p99.9 | Server p50 / p99 / p99.9 | Lowest server second |
|---|---|---|---|---|---|
| discard 90,000 A | 91,091 | 90,047 | 410 / 1803 / 3220 | 224 / 1195 / 2070 | 99.4% |
| r1 5,000 A / B | 5,032 / 4,975 | 4,988 / 4,988 | 351/657/1972 · 196/474/2346 | 180/428/944 · 95/237/988 | 97.2% / 97.2% |
| r2 5,000 A / B | 4,988 / 4,988 | 4,989 / 4,988 | 349/721/2624 · 197/384/2334 | 161/435/1091 · 92/229/779 | 97.2% / 97.3% |
| r3 5,000 A / B | 4,974 / 4,929 | 4,988 / 4,988 | 347/682/2460 · 196/383/2070 | 163/430/983 · 94/234/817 | 97.3% / 97.2% |
| r1 15,000 A / B | 15,152 / 15,066 | 15,022 / 15,022 | 277/651/1898 · 182/431/2352 | 140/460/638 · 94/281/602 | 98.4% / 98.4% |
| r2 15,000 A / B | 15,020 / 15,021 | 15,022 / 15,022 | 279/652/2046 · 182/429/2334 | 141/455/658 · 94/282/715 | 98.4% / 98.4% |
| r3 15,000 A / B | 15,196 / 15,021 | 15,022 / 15,022 | 276/650/2007 · 182/419/2200 | 139/459/643 · 94/279/589 | 98.5% / 98.4% |
| r1 30,000 A / B | 29,982 / 29,983 | 30,071 / 30,072 | 274/775/1716 · 209/785/1859 | 146/538/994 · 111/453/1036 | 98.9% / 98.8% |
| r2 30,000 A / B | 29,814 / 29,984 | 30,071 / 30,071 | 275/763/2039 · 209/872/2714 | 146/536/990 · 111/469/1100 | 98.9% / 98.9% |
| r3 30,000 A / B | 30,070 / 30,071 | 30,071 / 30,071 | 273/750/1610 · 209/855/1997 | 144/534/972 · 111/471/1081 | 98.9% / 98.9% |
| r1 45,000 A / B | 45,073 / 45,075 | 45,075 / 45,076 | 307/1598/2534 · 258/1629/2438 | 166/959/1649 · 136/953/1669 | 99.2% / 99.2% |
| r2 45,000 A / B | 45,203 / 45,075 | 45,076 / 45,076 | 305/1569/2356 · 257/1651/2626 | 165/948/1591 · 136/960/1717 | 99.2% / 99.2% |
| r3 45,000 A / B | 45,075 / 45,206 | 45,075 / 45,076 | 305/1587/2398 · 257/1635/2468 | 164/959/1621 · 136/951/1655 | 99.2% / 99.2% |
| r1 60,000 A / B | 60,085 / 60,085 | 60,084 / 60,084 | 353/1668/2510 · 313/1646/2452 | 191/1065/1721 · 164/1034/1705 | 99.4% / 99.4% |
| r2 60,000 A / B | 60,085 / 60,085 | 60,084 / 60,084 | 352/1630/2408 · 313/1679/2514 | 191/1053/1682 · 164/1044/1734 | 99.4% / 99.4% |
| r3 60,000 A / B | 59,911 / 60,085 | 60,085 / 60,085 | 351/1644/2410 · 311/1648/2402 | 190/1053/1681 · 164/1032/1690 | 99.4% / 99.4% |
| r1 90,000 A / B | 90,023 / 90,023 | 90,023 / 90,023 | 411/1601/2330 · 344/1548/2334 | 224/1121/1710 · 180/1044/1664 | 99.3% / 99.2% |
| r2 90,000 A / B | 90,023 / 90,023 | 90,023 / 90,023 | 406/1572/2288 · 348/1555/2328 | 221/1098/1672 · 181/1056/1667 | 99.3% / 99.3% |
| r3 90,000 A / B | 90,023 / 90,024 | 90,023 / 90,023 | 410/1594/2316 · 347/1538/2298 | 223/1112/1696 · 182/1042/1642 | 99.2% / 99.3% |
| r1 100,000 A / B | 100,030 / 100,031 | 100,029 / 100,030 | 443/1700/2522 · 373/1594/2412 | 241/1197/1840 · 194/1095/1746 | 99.3% / 99.4% |
| r2 100,000 A / B | 100,031 / 100,032 | 100,030 / 100,029 | 436/1667/2416 · 376/1603/2388 | 238/1185/1768 · 195/1100/1708 | 99.3% / 99.4% |
| r3 100,000 A / B | 100,030 / 100,031 | 100,029 / 100,030 | 439/1659/2408 · 380/1607/2392 | 239/1165/1764 · 197/1101/1729 | 99.4% / 99.4% |
| lad 105,000 B (x3) | 105,030 / 105,031 / 105,030 | 105,031 / 105,032 / 105,031 | 388/1684/2544 · 394/1643/2448 · 397/1688/2544 | 201/1145/1817 · 203/1133/1774 · 204/1156/1799 | 99.4% |
| lad 115,000 B (x3) | 115,030 / 115,029 / 115,030 | 115,029 / 115,026 / 115,027 | 521/1949/2872 · 500/1958/3042 · 469/1875/2786 | 265/1365/2078 · 254/1369/2170 · 239/1306/2005 | 99.5% to 99.6% |
| lad 130,000 B (x3) | 130,066 / 130,069 / 130,067 | 130,067 / 130,069 / 130,069 | 696/2528/4034 · 668/2512/3682 · 698/2500/3714 | 353/1795/2818 · 341/1796/2732 · 355/1789/2718 | 99.5% |
| lad 140,000 B (x3) | 140,036 / 140,094 / 140,092 | 140,039 / 140,094 / 140,094 | 813/3268/10552 · 825/3012/4500 · 840/2924/4424 | 417/2338/5292 · 422/2182/3386 · 427/2094/3248 | **50.7%** / 99.5% / 99.4% |
| lad 140,000 A (x3) | 140,093 / 140,094 / 140,095 | 140,093 / 140,095 / 140,095 | 761/2814/4456 · 735/2698/4392 · 739/2622/3800 | 401/2017/3284 · 388/1972/3106 · 390/1913/2786 | 99.3% to 99.5% |

The client count differs from the server count by up to 3.5% at 5,000 (4,929 to 5,032 against 4,988 or 4,989): a client worker's snapshot that arrives late is counted in the next second (about 14.5 sessions a second over the window at 5,000, 43.6 at 15,000). The server count of B equals that of A within 0.01% in every round run.

Every ladder run started 100% of its planned sessions (not offer bound). Hub `reset_queue_full` and `syn_dropped_backlog` are 0 in every run except `lad1-140000-B`.

## lad1-140000-B

Exit 1, runner verdict `passed False`: 137,925 failed sessions (about 1.6% of the run), hub `reset_queue_full` 112,036 and `syn_dropped_backlog` 1,067,434 at their maxima, steal 0.0%, no signal exit. The server series per second (jsonl lines 0 to 66) holds 139,255 to 140,810 from line 2 to line 56, then falls: 137,970, 74,606, 70,970, 72,036, 70,081, 89,064, 91,855, 76,728 at lines 57 to 64, at the end of the steady phase. The window of the figures is lines 15 to 58, so it holds only the first two falling seconds; that is why the window's completed rate is 140,036 while the run failed. The other two runs of B at 140,000 and the three of A have 0 failed sessions. One fall in three against none in three does not show that B lowers the level of record of main, which stays 140,000 on this shape.

## Throughput row (Gbit/s at 16 / 64 / 256 connections)

| Pair | A | B | B against A |
|---|---|---|---|
| 1 | 17.87 / 23.82 / 21.20 | 18.11 / 23.36 / 21.28 | +1.3% / -1.9% / +0.4% |
| 2 | 17.57 / 23.18 / 21.11 | 18.42 / 23.38 / 21.37 | +4.8% / +0.9% / +1.2% |

`handoff_dropped` 0 in every throughput run.

## The rule of TRN-42, clause by clause

B minus A, client p50 / p99 by round:

| Level | r1 | r2 | r3 | Mean p99 |
|---|---|---|---|---|
| 5,000 | -44.2% / -27.9% | -43.6% / -46.7% | -43.5% / -43.8% | -39.8% |
| 15,000 | -34.3% / -33.8% | -34.8% / -34.2% | -34.1% / -35.5% | -34.5% |
| 30,000 | -23.7% / +1.3% | -24.0% / **+14.3%** | -23.4% / **+14.0%** | +9.8% |
| 45,000 | -16.0% / +1.9% | -15.7% / +5.2% | -15.7% / +3.0% | +3.4% |
| 60,000 | -11.3% / -1.3% | -11.1% / +3.0% | -11.4% / +0.2% | +0.6% |
| 90,000 | -16.3% / -3.3% | -14.3% / -1.1% | -15.4% / -3.5% | -2.6% |
| 100,000 | -15.8% / -6.2% | -13.8% / -3.8% | -13.4% / -3.1% | -4.4% |

- (1) 5,000: met in three of three.
- (2) Met at 15,000, 45,000 (round 2 by the trade branch) and 60,000. **Missed at 30,000:** the p50 part holds (23.4 to 24.0% below A) and the mean part holds (837 against 763 µs, +9.8%), but the p99 part holds in one round of three; rounds 2 and 3 are 14.3% and 14.0% above A, beyond the owner's 10%. Rounds 2 and 3 of B at 30,000: steal 0.0%, lowest server second 98.9% of offered, 0 failed, server p99 469 and 471 against 536 and 534 (12.5% and 11.8% below A; round 1 15.8% below).
- (3) Met in three of three at 90,000 and 100,000.
- (4) Met in every round run: server count of B within 0.01% of A, 0 failed, lowest server second at least 97.2% of offered (no three seconds below 90%), hub `reset_queue_full` and `syn_dropped_backlog` 0.
- (5) **Missed** by `lad1-140000-B`. The throughput row holds (B at most 1.9% below A, `handoff_dropped` 0).

So B returns under acceptance item 2, and no default changes.

## Lane, worker and hub figures (per second, ranges over the three rounds)

| Level | Arm | Passes | Lane CPU (vCPU) | Lock wait (s/s) | Hub busy | Worker slices per session |
|---|---|---|---|---|---|---|
| 5,000 | A | 2.51M–2.52M | 1.08–1.11 | 0.05 | 0.02 | 4.44–4.52 |
| 5,000 | B | 2.75M–2.77M | 1.38–1.39 | 0.05 | 0.02 | 4.66–4.75 |
| 15,000 | A | 4.66M–4.69M | 2.21–2.22 | 0.22 | 0.05–0.06 | 4.09–4.14 |
| 15,000 | B | 5.08M–5.11M | 2.56–2.57 | 0.24 | 0.05 | 4.01–4.05 |
| 30,000 | A | 6.08M | 3.31 | 0.65–0.66 | 0.13 | 3.86–3.89 |
| 30,000 | B | 6.86M–6.91M | 3.75 | 0.67 | 0.12 | 3.59–3.60 |
| 45,000 | A | 6.47M–6.50M | 4.00–4.01 | 1.27–1.28 | 0.23 | 3.65–3.67 |
| 45,000 | B | 7.41M–7.46M | 4.43–4.46 | 1.31–1.32 | 0.22–0.23 | 3.45–3.48 |
| 60,000 | A | 6.13M–6.17M | 4.43–4.44 | 2.09–2.11 | 0.37 | 3.51–3.52 |
| 60,000 | B | 7.10M–7.13M | 4.83 | 2.11–2.13 | 0.36–0.37 | 3.38–3.39 |
| 90,000 | A | 5.01M–5.05M | 4.90–4.92 | 3.42–3.46 | 0.62 | 3.26–3.29 |
| 90,000 | B | 6.21M–6.37M | 5.27–5.29 | 2.91–2.98 | 0.56–0.57 | 3.35–3.37 |
| 100,000 | A | 4.70M–4.77M | 4.90–4.91 | 3.73–3.83 | 0.67–0.68 | 3.16–3.20 |
| 100,000 | B | 5.79M–5.91M | 5.28 | 3.31–3.40 | 0.63–0.64 | 3.25–3.28 |

Lock figures at 90,000, round 1: A pass hold / wait 2.204 / 0.458 s/s, 5.60M lock calls, 384k contended, wait/hold by caller pass 0.46/2.20, accept 0.42/0.02, connect 0.67/0.03, session 1.91/0.11; B 2.138 / 0.347, 6.94M calls, 342k contended, pass 0.35/2.14, accept 0.38/0.02, connect 0.58/0.03, session 1.60/0.09. The sleeps, the measured sleep, the run queue waits and the first event times of every run are in `raw/analyze.out` and the `stack second` lines of the raw logs.

Not stated here: the cause of the client p99 rise (45,000 on 2026-12-14, 30,000 here), and any comparison with the figures of step 4, which is another session.
