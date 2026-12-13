# TRN-41 round 4, step 1: 18 runs of 60 s at 100,000, 2026-12-13 (provisional)

**Provisional.** The raw run directory (`run/`, the agent logs, the jsonl, the plans, `steal.tsv`) and the build log are not in this commit: the laptop's sign-in was stale when they were to be copied out of the guest. They are on the guest's disk in `~/trn41-s1/` (a second copy in `~/trn41-s1-copy/`). `SHA256SUMS` holds the SHA-256 of every raw file as the run wrote it.

One fps-qa06 session, 08:25–09:00 UTC: the head of this PR (a1cbfc26, change 2 and the first event times, no change of behavior), built to `~/tgt-trn41-s1` on the guest's disk, forced AF_XDP, 8 workers, `--levels session_rate=100000 --steady 60 --repeat 18 --max-extensions 0`, no agent flag (the argv of the handoff's Host test, round 4 step 1), with `steal.sh` sampling `/proc/stat` each second.

`analyze.py` (the script of `../guest-2026-12-12-r4/`) gives `analyze.out`, over seconds 15 to 58 of each run.

## No fall in 18 runs

- Every run passed with 0 failed sessions, no `refused` in the guard line and no signal exit.
- **The server side has no second below 85% of its median in any of the 18 runs.** Its lowest second in each run is 99,297–99,454, at a median of 100,003–100,080.
- The client "low seconds" are k/8 of the rate, the snapshot seconds of `../guest-2026-12-12-r4/`, not falls.

This is the bar of the earlier note, 18 runs at 100,000 without a fall. It is met at change 2 with the first event times: no fall was seen at 100,000 at this head on this guest. What that means for the rest of round 4 is for the vetting. The falls of G0 (`../guest-2026-11-30-g0/`) were at the round 3 head under a smaller memory guard budget.

| | Over the 18 runs |
|---|---|
| Completed client sessions a second | 99,739–100,323 |
| Pass hold (s/s) | 2.25–2.35 |
| Client mean / p50 / p99 / p99.9 (µs) | 680–707 / 524–556 / 2782–2984 / 4284–5256 |
| Server mean / p50 / p99 / p99.9 (µs) | 361–376 / 243–260 / 2027–2188 / 3534–3814 |

The client mean rose from 680–685 µs in the first three runs to 692–707 µs in the later ones. It is the same build in one session; the change is small and not read further.

## Steal

Over the 2,970 seconds that `steal.sh` sampled, steal summed over the 8 vCPUs was at most 8 jiffies in a second (of 800) and 0.13 on average. No second reached 10. The host did not take the guest's CPUs during these runs.

## The first event times

Every one of the 18 runs set 41 to 47 of the first event times of the eight stacks, and the hub's first timer delay above 5 ms. The earliest in each run is a wait above 2 ms of a session or connect caller, now and then a pass above 2 ms. All of this happened in runs without a fall.

So at 100,000 the 2 ms and 5 ms thresholds are crossed in normal running, most likely during the start of the run. A first event time therefore marks the start of a fall only when it is set in the seconds of the fall. The per run times are in the raw logs on the guest (the last `stack lock lane N` and `stack second` lines of each run). They will be read against the agent's start when the raw files land.

A later change may raise the thresholds, or record the first event after the warm up, so that the times can tell a fall apart. That is for the vetting.
