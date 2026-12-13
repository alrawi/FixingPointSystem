# TRN-41 round 4: ladder at main (spin 64) and the post-merge session, on the guest, 2026-12-13 (provisional)

**Provisional.** The raw run directories are on the guest fps-qa06, in `~/trn41-ladder64` (218 files) and `~/trn41-post64` (206 files). Each has a `SUMS.sha256` listing every file; the SHA-256 of those lists is below. The raw files and the lists land with the next staging, and the figures below are recomputed from them then.

| Directory | SHA-256 of `SUMS.sha256` |
|---|---|
| `~/trn41-ladder64` | `2ee17efc23f9daff991e35571920d98124932b853fa2695d275bdc6fbdd6f800` |
| `~/trn41-post64` | `c74d63d9e3077cce2a0e9438eb3dd9108b3883ebc56263954befafa640ac8697` |

fps-qa06, forced AF_XDP, 8 workers, `--max-extensions 0`, `steal.sh` running, no build during runs. Every run exited 0 with 0 failed sessions. Figures are per second over seconds 15 to 58 of a 60 s run and 20 to 115 of a 120 s run; durations are in µs from the jsonl histograms.

## Ladder at main `81405bcf` (spin 64), 3 × 60 s per level

No level fell. The server's lowest second was at or above 99.3% of the offered rate in every run, no second on either side was below 85% except one client snapshot second at 105,000 (r3, 78,666; the server side held 104,372 that second), and the hub's `reset_queue_full` stayed 0.

| Level | Hub busy | Client p50 | Client p99 | Server p50 | Server p99 |
|---|---|---|---|---|---|
| 105,000 | 0.72–0.73 | 483–494 | 1865–2064 | 261–265 | 1320–1411 |
| 110,000 | 0.75–0.76 | 513–523 | 1977–1994 | 276–281 | 1399–1415 |
| 115,000 | 0.79 | 553–562 | 2108–2144 | 295–300 | 1505–1528 |
| 120,000 | 0.80–0.81 | 587–606 | 2266–2338 | 313–324 | 1621–1669 |
| 130,000 | 0.86–0.87 | 722–734 | 2644–2680 | 382–387 | 1925–1954 |
| 140,000 | 0.89–0.92 | 845–972 | 3094–3386 | 446–510 | 2266–2490 |

## Post-merge session (a discarded 60 s run at 90,000 first)

### Low rate, 5,000 for 60 s: `d0934edd` (spin 256) against main (spin 64), order swapped in pair 2

| Run | Client mean / p50 / p99 / p99.9 | Server mean / p50 / p99 / p99.9 |
|---|---|---|
| lr1 d09 | 268 / 205 / 899 / 2862 | 109 / 60 / 589 / 1203 |
| lr1 main | 352 / 348 / 677 / 2304 | 174 / 176 / 437 / 961 |
| lr2 main | 352 / 349 / 674 / 2038 | 174 / 174 / 443 / 1029 |
| lr2 d09 | 261 / 204 / 824 / 2190 | 106 / 60 / 570 / 982 |

Main's client p50 is about 70% above `d0934edd` in both pairs, which trips the rule (more than 10% in both pairs) and returns it to the vetting. At this rate the lanes sleep between sessions, and with 64 spin passes they are asleep sooner, so more sessions wait out a wake.

### Throughput row (best level, Gbit/s)

d09 22.31, main 22.36, d09 22.60, main 22.47: within 1%, no trip.

### Diagnostic, not a result: main against main with `--agent-flag lane-idle-sleep-us=1`, 90,000 for 120 s, three pairs

| Run | Client mean / p50 / p99 / p99.9 | Server mean / p50 / p99 | Hub |
|---|---|---|---|
| is1 main | 504 / 431 / 1636 / 2442 | 297 / 236 / 1138 | 0.65 |
| is1 sleep1 | 482 / 400 / 1676 / 2552 | 282 / 213 / 1154 | 0.62 |
| is2 main | 504 / 429 / 1647 / 2424 | 299 / 236 / 1155 | 0.64 |
| is2 sleep1 | 480 / 400 / 1643 / 2426 | 282 / 215 / 1140 | 0.63 |
| is3 main | 623 / 434 / 2784 / 30272 | 356 / 239 / 1567 | 0.64 |
| is3 sleep1 | 484 / 403 / 1656 / 2436 | 283 / 215 / 1147 | 0.63 |

is3 main had a tail episode (p99.9 30 ms). Per second over s20–115: lane sleeps 14.4–14.6k (main) against 17.8–18.5k; lane CPU 4.85–4.87 s/s against 5.04–5.07; lane run-queue wait 1.89–1.90 against 1.93–1.95; server-worker run-queue wait 1.26–1.29 against 1.18–1.20; client-worker 1.56–1.58 against 1.49–1.51; worker CPU per session 18.9–19.0 µs against 18.3–18.5.

Client p50 is 6.6–7.6% lower with the 1 µs sleep in all three pairs and p99 is within 5% in two, which meets the rule for returning it to the vetting.
