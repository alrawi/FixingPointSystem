## [2026-12-13] ingest | TRN-41: first event times per second, new thresholds, CLOCK_MONOTONIC (no change of behavior)

Issue #774. The follow-up to round 4, step 1 that the vetting of 2026-12-13 asked for (`2026-12-13T1000-decision-trn-41-step-1-read-step-2-spin-default.md`). In the 18 runs of 60 s at 100,000 the first event times latched once a run and normal running spent them all, so they could not say what came first in a fall.

- **Per second.** Each first event time is taken and reset by the per-second reader, like the `lk_*_max` figures: it is the `CLOCK_MONOTONIC` microseconds of the first event in that second, and 0 means none in that second. This holds for the first busy pass, the first hold of the lock by a pass, the first wait of each kind of caller, the first accept queue, and the hub's first timer delay.
- **Thresholds.** 16 ms for a busy pass, 4 ms for the hold of a pass, 10 ms for the hub's delay, 256 for the accept queue of one listener. The wait stays at 2 ms as one named constant (`FIRST_WAIT_US`), which the coordinator sets from the raw logs.
- **Clock.** `monotonic_us` calls `clock_gettime(CLOCK_MONOTONIC)` through `fps-backend-afxdp` (the module with `unsafe` for system calls), in place of the `Debug` form of `Instant` and `/proc/uptime`.
- **Tests.** A test of the clock (microseconds, not 0, not going back, agrees with `Instant`), per-second reset tests at the three levels, and the thresholds at their values on given nanoseconds. Two assertions that depended on the accuracy of a sleep are removed or replaced.

No guest run: the run of step 2 reads the lines. The keys of the agent lines are unchanged; their meaning is per second.

### Shared page notes

- **Agent page:** the `hub_first_lag_us` row and the lane line paragraph of `docs/wiki/Agent.md` are in this pull request (the agent commit).
- **Transport page:** the paragraph of round 4, step 1 is replaced by one that covers this follow-up.
- **Testing page:** no new test file.
