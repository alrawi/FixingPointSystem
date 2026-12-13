# TRN-41 round 4, step 2: the spin default, on the guest, 2026-12-13 (provisional)

**Provisional.** The raw run directories are not in this commit, because the laptop's sign-in was stale when they were to be copied out of the guest. They are on the guest's disk:

| Directory | Session |
|---|---|
| `~/trn41-s2` | first A/B |
| `~/trn41-s2-ladder-256`, `~/trn41-s2-ladder-32` | ladders |
| `~/trn41-sweep` | sweep |
| `~/trn41-s3` | formal A/B |

`SHA256SUMS` holds the SHA-256 of the guest's checksum list of each directory (`~/sums-<dir>.txt`, one line per raw file as the runs wrote it) and of each analysis output (`~/analyze-<session>.out`). The raw files and those lists land, and the figures are recomputed, before the next change of round 4 is submitted.

All runs are on fps-qa06 with forced AF_XDP, 8 workers, the memory guard at its default, `--max-extensions 0` and `steal.sh` running. The figures are per second over seconds 20 to 115 of a 120 s run and 15 to 58 of a 60 s run. Durations are in µs, from the jsonl histograms. `analyze.py` is the script of `../guest-2026-12-12-r4/`.

**Every run of the day had 0 failed sessions inside its window and no server-side second below 85% of its median.** The one exception is noted under the ladders.

## 1. First A/B: 32 against 256

Session 10:00–11:15 UTC, `a77f02e4` against the first head of this PR (`baee2c71`), no agent flag. Three pairs of 120 s at 90,000 and three pairs of 60 s at 100,000.

| 90,000 | 256 | 32 |
|---|---|---|
| Client mean | 576–640 | 529–532 |
| Client p50 | 439–440 | 472–477 (+7.5 to +8.4%) |
| Client p99 | 2426–2740 | 1482–1496 |
| Server p50 | 205–206 | 272–276 |
| Hub busy | 0.59 | 0.66–0.67 |
| Lane CPU | 5.83–5.85 | 4.20–4.23 |

At 100,000 the client p50 was 527–531 at 256 and 507–508 at 32, and the client p99 2878–3026 against 1573–1594.

The client p50 tripped the rule in all three pairs, and so did the hub. The vetting held 32.

## 2. Ladders: 256 and 32, 105,000 to 120,000

Session from 11:21 UTC, at `a77f02e4`, three runs of 60 s at each level. The 256 ladder ran first, then the 32 ladder; they were not interleaved.

- **No level fell at either spin.** All 24 runs held their level on the server side; the lowest server second was 104,310 at 105,000 and 119,435 at 120,000. Nothing was refused.
- **So neither ladder found the overload of the cause item.** The client could offer 120,000 and the stack completed it.

One 256 run at 120,000 (`l120000-r2`) had **6,225 client sessions failed with `unexpected_reset`**, all in seconds 8–10, before the window. The hub's counters account for every one of them:

| Second | Hub resets, queue full | Aborted | Hub queue depth, max | Longest pass (µs) | Longest pass hold (µs) | Server accept queue | Server backlog | Client live |
|---|---|---|---|---|---|---|---|---|
| 8 | 0 | 0 | 120 | 4,690 | 1,854 | 40 | 58 | 482 |
| 9 | 3,742 | 3,742 | 1,024 | 60,689 | 18,611 | 5,987 | 7,491 | 15,850 |
| 10 | 2,483 | 2,483 | 1,024 | 65,712 | 3,791 | 5 | 35 | 181 |
| 11 | 0 | 0 | 88 | 5,264 | 711 | 86 | 97 | 320 |

The hub lagged 20.6 ms in second 9. A pass of 60–66 ms filled the hub's queue to its cap of 1,024, the hub reset the sessions it could not queue (`reset_queue_full`), and the run recovered in second 11. `reset_no_call` stayed 0.

It is one warm-up event in six runs at 120,000, 20% above the T1 rate. It belongs to the cause item and is not filed as a bug: the vetting asked for a bug only if the hub did not account for the resets, or if a pass hold of tens of milliseconds showed on every lane. The longest hold was 18.6 ms; the per-lane holds are in the raw logs.

## 3. Sweep: 256, 128, 64 and 32

Session after the ladders, ended by 13:10 UTC, at `a77f02e4`, one binary. 256 ran with no flag and the others with `--agent-flag lane-spin-passes=N`. There were three rounds of 120 s at 90,000 and two rounds of 60 s at 45,000, in rotating order.

| 90,000 | Client p50 | Client p99 | Hub | Lane CPU |
|---|---|---|---|---|
| 256 | 445–456 | 2524–3170 | 0.59–0.61 | 5.81–5.83 |
| 128 | 406–410 | 1900–1921 | 0.57–0.58 | 5.46 |
| 64 | 421–424 | 1605–1628 | 0.63–0.64 | 4.87–4.89 |
| 32 | 479–481 | 1491–1500 | 0.67 | 4.22 |

At 45,000 the client p50 was 316–319 at 256, 321 at 128, 314 at 64 and 365 at 32.

32 reproduced the first A/B, so the sweep is read. Both 64 and 128 met the pick rule fixed before the sweep, and the rule takes the smaller, so **64**.

## 4. Formal A/B: 64 against 256

Session 13:22–13:48 UTC, `d0934edd` (main: change 2, step 1 and the first event times per second) against `7959d3af` (this PR at 64), no agent flag. Three pairs each at 90,000 (120 s), 100,000 (60 s) and 45,000 (60 s); pairs 1 and 3 ran the parent first.

| | 256 (main) | 64 |
|---|---|---|
| 90k client mean / p50 / p99 | 614–694 / 464–469 / 2660–3166 | 511–514 / 433–436 / 1680–1692 |
| 90k client p99.9 | 4188–21728 | 2458–2566 |
| 90k server mean / p50 / p99 | 329–375 / 216–219 / 1968–2254 | 303–305 / 238–240 / 1178–1182 |
| 90k hub | 0.61–0.62 | 0.64–0.65 |
| 100k client mean / p50 / p99 | 719–742 / 562–571 / 2938–3178 | 548–553 / 467–470 / 1767–1807 |
| 100k server p50 | 262–267 | 253–254 |
| 100k hub | 0.71–0.72 | 0.70 |
| 45k client mean / p50 / p99 | 418–540 / 321–331 / 1758–4184 | 374–378 / 318–319 / 1460–1496 |
| 45k server p50 | 147–152 | 174–175 |
| 45k hub | 0.31–0.32 | 0.24–0.25 |

- **Every session clause of the rule passes in all nine pairs.** Against 256, 64 has:
  - client p50 6–7% lower at 90,000, 17% lower at 100,000 and 1–4% lower at 45,000;
  - client p99 36–47% lower at 90,000, 42–44% at 100,000 and 15–64% at 45,000;
  - the same completed rate, and no fall at 100,000.
- **The hub clause, below 0.60 at 90,000, is missed by both arms.** Main is at 0.61–0.62 itself. The vetting of 2026-12-13 merges 64 and reads the summary's hub trigger on the step 3 session.
- **The server-side median rose at 90,000 (+9 to +11%) and at 45,000 (+15 to +19%) and fell at 100,000 (−3 to −5%), while the client's fell everywhere.** At 64 the lane sleeps in the gaps between busy passes, and nothing wakes it early, so the frame hops inside a server session wait for the lane more often. The client duration also covers the connect and accept path, which is faster at 64: fewer long passes and pass holds, as AGT-32 showed for spin 32 on 2026-11-30. The difference between client p50 and server p50 fell from about 248 to about 196 µs at 90,000.
- **The tail episodes** (a p99.9 of 17–22 ms) were all at 256 and all in the first pair of their level: `p1-90000-parent` and `p1-45000-parent`. They had 0 failed sessions.
- **One run overlapped a build.** A cargo build ran on the guest for about 14 s at 13:52:51–13:53:05 UTC. By its log the last run (`p3-45000-head`) had ended at 13:48. Its figures read like its sister runs (client mean 374 against 376–378).
- **The baseline drifted during the day.** Main at 256 read a client p50 of 422–429 µs in the morning sessions (`../guest-2026-12-13-c3/`) and 464–469 here, and the hub went from 0.57–0.59 to 0.61–0.62. #800 and #803 merged in between and were not measured against their parents, and the same binary also moved by about 15 µs between sessions. A pair of 53b53d87 against d0934edd would settle which.
