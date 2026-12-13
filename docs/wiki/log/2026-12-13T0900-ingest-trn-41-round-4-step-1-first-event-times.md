## [2026-12-13] ingest | TRN-41 round 4, step 1: first event times (no change of behavior)

Issue #774. Step 1 of the round 4 order of `2026-12-13T0730-decision-trn-41-change-3-held-round-4-order.md`: each stack notes the time of the first pass above 2 ms, the first hold of a pass above 2 ms, the first wait above 2 ms of each kind of caller, and the first accept queue above 256 at its server host; the hub notes its first timer delay above 5 ms. All are microseconds of `CLOCK_MONOTONIC`, 0 means never, and each is set once, so the eight stacks and the hub compare. The lane thread's CPU time, run queue wait, and slices were already read from `schedstat` (`LoopStats::thread`) and are now printed per lane.

The branch is based on `66db97fa` (change 2, #793). Change 3 (#798) is not in it. Three commits: the TRN paths, the agent lines (outside workstream TRN, allowed by the coordinator in this pull request), and the host test with its docs. The tests run without root: a sleeping holder of the lock for 5 ms sets the first hold once and a later hold does not move it, a wait is noted for its caller, 257 queued connections set the accept queue time, a busy pass of 4 ms and a task that blocks the hub thread set theirs. `steal.sh` samples the steal time of the guest once a second for the 18 runs of 60 s at 100,000, because `bench/qa06/run.sh` reports one figure for a whole run.

Not measured yet: the 18 runs at this head. The handoff holds the host test.

### Shared page notes

- **Agent page:** the rows and the lane line paragraph of `docs/wiki/Agent.md` are in this pull request (the agent commit).
- **Testing page:** no new test file. The tests are in `lockstat.rs`, `lib.rs` and `loopstat.rs` unit tests, `transport.rs` unit tests, and `tests/stack_second.rs`.
- **Module-Development:** no entry.
