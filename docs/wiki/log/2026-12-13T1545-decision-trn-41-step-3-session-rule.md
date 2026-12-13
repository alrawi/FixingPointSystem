## [2026-12-13] decision | TRN-41: change 3 holds for one session against main at 64; 3b part 1 is dropped

The vetting agent read the three-arm session of 2026-12-13 on #804. The arms were main at 256, change 3 merged with main, and 3b part 1; each ran three rounds of 120 s at 90,000.

- **Change 3 at current main is inside the bars, but only formally.** Its client p99 was 4.6% and 1.3% above main in the two clean rounds. It frees the hub, 0.50 to 0.52 against 0.61 to 0.62.
- **It was measured against the wrong parent.** The plan compares change 3 with the head of step 2, which is now main at 64.
- **3b part 1 equals change 3 on every figure,** including the worker CPU per session (17.4 to 17.6 µs against 16.4 for main). It is dropped.
- **The likely site of the worker cost is a cache line,** not `publish`. The `wake` fields sit beside the lane's per-pass counters. This is to check before any further 3b.

Decision:
- #804 reverts 3b part 1, keeps the vetting fixes, and adds a test for the `kick` fix that fails before it.
- After #802 (spin 64) merges, one session compares main at 64, #804, and #804 at spin 128. Its rule is in `plan/work-packages.yaml`.
- Change 3 does not merge until today's raw files are off the guest and committed.
