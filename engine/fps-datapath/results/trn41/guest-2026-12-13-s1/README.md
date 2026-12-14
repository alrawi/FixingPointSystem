# TRN-41 round 4, step 1: 18 runs of 60 s at 100,000, 2026-12-13

The raw files are in this directory: `raw/trn41-s1/`, `raw/s1-build.log`. `SHA256SUMS` holds the SHA-256 of every raw file as the runs wrote it on the guest; the committed copies have MAC addresses replaced by `<removed>` and the jsonl gzipped, so check them against the sums after undoing both. The figures below were computed on the guest from these files, and a spot check from the committed copies (the low-rate run lr1 main of the post-merge session) reproduces them.

One fps-qa06 session, 08:25–09:00 UTC: the head of this PR (a1cbfc26, change 2 and the first event times, no change of behavior), built to `~/tgt-trn41-s1` on the guest's disk, forced AF_XDP, 8 workers, `--levels session_rate=100000 --steady 60 --repeat 18 --max-extensions 0`, no agent flag (the argv of the handoff's Host test, round 4 step 1), with `steal.sh` sampling `/proc/stat` each second.

`analyze.py` (the script of `../guest-2026-12-12-r4/`) gives `analyze.out`, over seconds 15 to 58 of each run.

## No fall in 18 runs

- Every run passed with 0 failed sessions, no `refused` in the guard line, `handoff_dropped` 0, `syn_dropped_backlog` 0 and no signal exit.
- **The server side has no second below 85% of its median in any of the 18 runs.** Its lowest second in each run is 99,297–99,454, at a median of 100,003–100,080.
- The client "low seconds" are k/8 of the rate, the snapshot seconds of `../guest-2026-12-12-r4/`, not falls.

This is the bar of the earlier note, 18 runs at 100,000 without a fall. It is met at change 2 with the first event times: no fall was seen at 100,000 at this head on this guest (0 of 18 still allows a fall rate up to about 15% a run). It closes the 60 s fall at 100,000 and no acceptance item of TRN-41 (vetting of 2026-12-13). The memory guard does not explain G0's falls (`../guest-2026-11-30-g0/`): a passing G0 run grew 122 MiB within a budget of about 9.5 GiB with 0 refused, and in the fall run the client resets came first and the refusals after. What differs from G0 is the head (round 3 then, change 2 now) and the guest kernel (7.0.0-43 then, 7.0.0-44 now); no parent run at 100,000 was made in December.

| | Over the 18 runs |
|---|---|
| Completed client sessions a second | 99,739–100,323 |
| Pass hold (s/s) | 2.25–2.35 |
| Hub busy (s/s) | 0.68–0.72 |
| Client mean / p50 / p99 / p99.9 (µs) | 680–707 / 524–556 / 2782–2984 / 4284–5256 |
| Server mean / p50 / p99 / p99.9 (µs) | 361–376 / 243–260 / 2027–2188 / 3534–3814 |

The client mean rose from 680–685 µs in the first three runs to 691–707 µs in the later ones, the same build in one session. Change 2's three runs at 100,000 of 2026-12-12 (another session) had 638–655 µs.

## Steal

Over the 2,970 seconds that `steal.sh` sampled, steal summed over the 8 vCPUs was at most 8 jiffies in a second (of 800) and 0.13 on average. No second reached 10. The host did not take the guest's CPUs during these runs.

## The first event times

Every one of the 18 runs set 41 to 47 of the first event times of the eight stacks, and the hub's first timer delay above 5 ms, in runs without a fall. The earliest in each run is a wait above 2 ms of a session or connect caller, now and then a pass above 2 ms. These crossings happen in steady seconds: over seconds 15 to 58 of every run the longest pass is 6.1–10.9 ms and the longest hold of a pass 2.5–4.4 ms (`analyze.out`). The times latch once a run, so all of them were spent in normal running and cannot mark a fall.

The vetting of 2026-12-13 asks for a follow-up with no change of behavior: the first event times reset each second (as the `lk_*_max` figures do, which is what the deliverable said), a CLOCK_MONOTONIC read in place of the base taken from the `Debug` form of `Instant`, and thresholds of 16 ms for a pass, 4 ms for the hold of a pass, 10 ms for the hub's delay, 256 for the accept queue, and for the waits the smallest of 2, 4 and 8 ms that at most 1% of lane-seconds of these 18 runs exceed (read from the raw logs when they land).
