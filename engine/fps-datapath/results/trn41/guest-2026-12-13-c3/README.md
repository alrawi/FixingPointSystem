Change 3 was not merged (vetting of 2026-12-13, after the step 3 session; see guest-2026-12-13-st3/ and the decision log of 2026-12-13T2100).

# TRN-41 round 4, change 3, on the guest, 2026-12-13 (provisional)

**Provisional.** The raw run directories and build logs (`c3-build-c.log`, `c3-build-h.log`; the parent binary is the build of 53b53d87 of 2026-11-30, `../guest-2026-12-12-r4/r4-build-head.log`) are not in this commit: the laptop's sign-in was stale again when they were to be copied out of the guest. They are on the guest's disk in `~/res-c3/` (a second copy in `~/res-c3-copy/`), with the binaries in `~/tgt-trn41-{p,c,h}`. `SHA256SUMS` holds the SHA-256 of every raw file as the runs wrote it. The raw files land before this README's figures are relied on for the next change.

These are fps-qa06 runs with forced AF_XDP, 8 workers, the memory guard at its default, `--max-extensions 0` and no agent flag, all in one guest session (the script is in the handoff's Host test of change 3; the runs began about 04:55 UTC, after a first start at 03:35 UTC stopped because `cargo` was not on the path of the build):

- `p-1..3`: the parent 53b53d87 (change 2 head), 120 s at 90,000;
- `c-1..3`: change 3 alone (3cf09167), 120 s at 90,000, alternating with `p`;
- `h`: 6eff3b42 (change 3 and `pass_free`) with the agent's `pass_free` field, 120 s at 90,000;
- `c-100k`: change 3 alone, 3×60 s at 100,000;
- `tp-p-1, tp-c-1, tp-p-2, tp-c-2`: the throughput row (default ladder), alternating, parent first.

Every run passed with 0 failed sessions. `analyze.py` (the script of `../guest-2026-12-12-r4/`) computes the figures of the session-rate runs; `analyze.out` is its output (it prints `ZeroDivisionError` for the twelve throughput logs, which have no session window). The throughput figures are the best level of each run's `summary.md`; `pass_free` and the figures of the lane table below are read from the same `stack second` lines over the same window. Lock figures are per second over seconds 20 to 115 of a 120 s run (15 to 58 of a 60 s run), session durations in µs from the jsonl histograms over the same window.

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

**The sessions are slower.** In all three pairs the client mean is 5–6% longer (562–565 to 590–596 µs), the client p50 2–4% longer, the server mean 9–11% and the server p50 4–7% longer, and the client p99 longer by 3–9%. The client p99.9 is mixed (pair 3: 3870 to 3858). The completed rate is the same. **The method item's bar is tripped:** the client p99 is above the parent by 7.2%, 9.4% and 3.3%, more than 5% in pairs 1 and 2 (`plan/work-packages.yaml`, TRN-41 method item). The client p50 (+4.3%, +2.1%, +3.7%), the completed rate and the pass hold stay inside their bars. The vetting of 2026-12-13 holds the change; see the lane table below.

## The lane: sleeps and run queues

Read from the `stack second` lines, seconds 20 to 115:

| Run | Lane sleeps/s | Busy passes | Lane run-queue wait | Lane CPU | Server worker run-queue wait | Client worker run-queue wait | Hub run-queue wait |
|---|---|---|---|---|---|---|---|
| p-1 | 6,372 | 0.31M | 1.594 | 5.841 | 1.114 | 1.690 | 0.298 |
| c-1 | 7,223 | 0.32M | 1.707 | 5.677 | 1.315 | 1.870 | 0.286 |
| p-2 | 6,152 | 0.30M | 1.616 | 5.840 | 1.114 | 1.709 | 0.294 |
| c-2 | 7,176 | 0.31M | 1.726 | 5.665 | 1.281 | 1.846 | 0.276 |
| p-3 | 6,029 | 0.31M | 1.646 | 5.811 | 1.135 | 1.712 | 0.292 |
| c-3 | 7,089 | 0.32M | 1.707 | 5.684 | 1.356 | 1.906 | 0.293 |

With change 3 the lanes sleep 13–18% more often, and the workers wait 15–20% longer on a run queue (server) and 9–11% (client). The spin budget counts passes (`engine/fps-datapath/src/lib.rs`, 256 by default), and an empty pass is now cheaper, so the lane spins for less time before it sleeps; a sleeping lane is away from its queues, and its wake-ups contend with the workers for the 8 vCPU. This was the vetting's first reading. A diagnostic run refutes it:

**Diagnostic, not a result** (a second guest session, 06:27–07:00 UTC, three alternating pairs of 120 s at 90,000, the parent with no flag against change 3 with `--agent-flag lane-spin-passes=352`, 0 failed; results on the guest in `~/res-c3s/`):

| Arm | Pass hold | Lane passes | Lane sleeps/s | Lane CPU | Server / client worker run-queue wait | Client mean / p50 / p99 / p99.9 | Server mean / p50 / p99 |
|---|---|---|---|---|---|---|---|
| parent | 2.04–2.08 | 8.4M–9.0M | 5,675–6,212 | 5.82–5.83 | 1.13–1.16 / 1.71–1.75 | 573–582 / 437–448 / 2358–2456 / 3754–3844 | 306–312 / 204–210 / 1743–1849 |
| change 3, spin 352 | 1.34–1.36 | 11.7M–12.0M | 5,275–5,412 | 5.82 | 1.22–1.32 / 1.88–1.95 | 649–662 / 476–490 / 2780–3038 / 4212–5000 | 353–361 / 224–228 / 2120–2290 |

With a larger spin budget the lanes sleep less often than the parent's and use the same CPU, yet the sessions are slower still (client mean +13%, p99 +17–24%), and the workers still wait about 15% longer on a run queue. Lane sleeps are not the cause, and the first vetting's reading above was wrong.

**Worker CPU.** From the same `stack second` lines (s20–115, the twelve runs of both sessions), the server and client workers used 15.6–16.4 µs of CPU per session with the parent and 17.1–17.5 µs with change 3 (+8 to 10%, at 256 and at 352 alike), while the hub used slightly less (0.20 against 0.21 s/s). For the session, connect and accept callers, the contended calls per call fell (0.141–0.145 to 0.117–0.120) and the wait per call stayed flat (1.8–2.0 µs both). The vetting reads this as a cost on the workers' side of the change; the likely site is `Inner::publish` (`engine/fps-tcp-own/src/lib.rs`), which every caller now runs at each unlock with the mutex held. The guest kernel (7.0.0-44-generic) runs lazy preemption. The vetting of 2026-12-13 keeps change 3 unmerged and brings it back unchanged after the default of `spin_passes` is settled (#799).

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

Change 3's mean is 0.9% below the parent's (expected within 3%), on two runs an arm (−2.3% and +0.6% by pair).
