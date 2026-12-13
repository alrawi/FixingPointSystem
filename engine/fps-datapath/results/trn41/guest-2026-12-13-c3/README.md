# TRN-41 round 4, change 3, on the guest, 2026-12-13 (provisional)

**Provisional.** The raw run directories and build logs are not in this commit: the laptop's sign-in was stale again when they were to be copied out of the guest. They are on the guest's disk in `~/res-c3/` (a second copy in `~/res-c3-copy/`), with the binaries in `~/tgt-trn41-{p,c,h}`. `SHA256SUMS` holds the SHA-256 of every raw file as the runs wrote it. The raw files land before this README's figures are relied on for the next change.

These are fps-qa06 runs with forced AF_XDP, 8 workers, the memory guard at its default, `--max-extensions 0` and no agent flag, all in one guest session (the script is in the handoff's Host test of change 3; the runs began about 04:55 UTC, after a first start at 03:35 UTC stopped because `cargo` was not on the path of the build):

- `p-1..3`: the parent 53b53d87 (change 2 head), 120 s at 90,000;
- `c-1..3`: change 3 alone (3cf09167), 120 s at 90,000, alternating with `p`;
- `h`: 6eff3b42 (change 3 and `pass_free`) with the agent's `pass_free` field, 120 s at 90,000;
- `c-100k`: change 3 alone, 3×60 s at 100,000;
- `tp-p-1, tp-c-1, tp-p-2, tp-c-2`: the throughput row (default ladder), alternating, parent first.

Every run passed with 0 failed sessions. `analyze.py` (the script of `../guest-2026-12-12-r4/`) computes every figure; `analyze.out` is its output. Lock figures are per second over seconds 20 to 115 of a 120 s run (15 to 58 of a 60 s run), session durations in µs from the jsonl histograms over the same window.

## The three pairs at 90,000

| Pair | Arm | Pass hold | Pass wait | Pass lock calls | Lane passes | Lock wait (all) | App waits (accept+connect+session) | Hub busy | Client mean / p50 / p99 / p99.9 | Server mean / p50 / p99 / p99.9 |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | parent | 1.97 | 0.23 | 9.45M | 8.95M | 2.93 | 2.70 | 0.57 | 562 / 422 / 2382 / 3818 | 299 / 197 / 1771 / 3186 |
| 1 | change 3 | 1.33 | 0.12 | 0.44M | 11.51M | 2.82 | 2.71 | 0.49 | 593 / 440 / 2554 / 4064 | 331 / 211 / 1923 / 3212 |
| 2 | parent | 1.99 | 0.23 | 9.27M | 8.78M | 2.96 | 2.73 | 0.58 | 565 / 429 / 2420 / 3814 | 303 / 201 / 1817 / 3238 |
| 2 | change 3 | 1.34 | 0.12 | 0.44M | 11.58M | 2.81 | 2.69 | 0.49 | 596 / 438 / 2648 / 4304 | 333 / 210 / 1982 / 3350 |
| 3 | parent | 2.02 | 0.25 | 9.32M | 8.82M | 3.06 | 2.81 | 0.59 | 563 / 429 / 2390 / 3870 | 302 / 202 / 1792 / 3224 |
| 3 | change 3 | 1.34 | 0.12 | 0.45M | 11.36M | 2.86 | 2.75 | 0.50 | 590 / 445 / 2470 / 3858 | 329 / 213 / 1869 / 3082 |

**The lock figures meet the expectations of the plan:** pass lock calls fall from 9.3M–9.5M to 0.44M–0.45M a second (expected under 0.6M), the pass hold from 1.97–2.02 to 1.33–1.34 s/s (expected at most 2.0), the pass wait from 0.23–0.25 to 0.12 (expected under 0.2), and the hub's busy time from 0.57–0.59 to 0.49–0.50 (expected at most 0.60). The app waits are 2.69–2.75 against 2.70–2.81 (expected at most 3.0): they did not fall, and the session wait rose a little (1.63–1.71 to 1.74–1.78). The lane makes 11.4M–11.6M passes a second against 8.8M–9.0M, as an empty pass is now cheap.

**The sessions are slower.** In all three pairs the client mean is 5–6% longer (562–565 to 590–596 µs), the client p50 3–5% longer, the server mean 9–11% and the server p50 4–7% longer, and the client p99 longer by 3–9%. The client p99.9 is mixed (pair 3: 3870 to 3858). The completed rate is the same. By the method item, which judges a change by its session durations and not by the lock figures, change 3 does not improve the sessions; it makes them slower by a few percent while it takes the lock off the empty passes.

## Low seconds

The server side has no second below 85% of its median in any run. The client seconds below 85% (parent 10, 5, 13; change 3 0, 4, 15; head 9; 100,000: 6, 0, 3) are all k/8 of the offered rate, the snapshot seconds of `../guest-2026-12-12-r4/` (a late client worker's snapshot counted in the next second), not falls.

## The head (pass_free)

The head reads like change 3 alone (pass hold 1.34, 0.44M lock calls, client mean 596 µs). Of its 10.99M passes a second, 10.76M took no lock (`pass_free`, 98%).

## 100,000

The three runs of 60 s with change 3 alone completed 100,031–100,324 sessions a second with 0 failed. Pass hold 1.46–1.48 s/s, hub busy 0.55–0.56, client mean 656–673 µs, p99 2916–3024 µs, p99.9 4796–5392 µs, each a little above change 2's 100,000 runs of 2026-12-12 (pass hold 2.15–2.23, client mean 638–655, p99 2698–2792), which ran in another session.

## Throughput

| Run | Arm | Best level (Gbit/s) |
|---|---|---|
| tp-p-1 | parent | 23.19 |
| tp-c-1 | change 3 | 22.65 |
| tp-p-2 | parent | 23.23 |
| tp-c-2 | change 3 | 23.37 |

Change 3's mean is 0.9% below the parent's (expected within 3%).
