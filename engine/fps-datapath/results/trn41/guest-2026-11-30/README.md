# TRN-41 guest jobs, 2026-11-30 (the vetting agent's jobs at f52d1fe2)

These runs are on fps-qa06, using the agent built at f52d1fe2 (the commit of the 2026-11-29 runs in `../guest-2026-11-29b/`). They use forced AF_XDP, 8 workers, the memory guard at its default, and session_rate. The scripts `threads.sh` and `perf_split.py` come from wp/TRN-41 round 2.

| Run | Attempted | Failed | Verdict |
|---|---|---|---|
| 60 s at 94,868, thread sampler without perf | 5,931,871 | 0 | pass |
| 60 s at 100,000, thread sampler without perf | 6,253,449 | 0 | pass |
| 120 s at 90,000, sampler with perf under sudo | 11,028,574 | 0 | pass |

On 2026-11-29 the 10 s ladders failed 100,000 in 3 of 3 repeats and 94,868 once. Here both levels passed 60 s, so neither produced the overload the jobs were meant to catch.

The perf split at 90,000, from `d2-perf-split.txt` (93.1% of samples covered, shares of the process):

| Part | Share | Lanes / workers / hub |
|---|---|---|
| other | 32.2% | 31.7 / 0.5 / 0.0 |
| kernel other | 23.2% | 18.0 / 5.2 / 0.0 |
| own stack | 9.2% | |
| session layer | 9.0% | 4.7 / 4.3 / 0.0 |
| kernel scheduler and locks | 5.7% | |
| handoff | 5.5% | |
| lane loop | 3.4% | |
| hub | 2.7% | |
| kernel rx (copy receive) | 0.9% | |
| splitter | 0.8% | |
| kernel tx (copy send) | 0.5% | |

The `RULES` of `perf_split.py` were written on a synthetic report, so "other" (32%, nearly all in the lanes) and "kernel other" (23%) still need the symbols of `perf-report.log` sorted into parts.

`perf.data` is not committed (large). MAC addresses are removed.
