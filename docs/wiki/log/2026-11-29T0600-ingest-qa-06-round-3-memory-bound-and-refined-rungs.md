## [2026-11-29] ingest | QA-06 round 3: memory bound cells, memory per side, refined rungs

QA-06 round 3 changed `bench/` only, from the acceptance items of 2026-11-29 and the decision entry `2026-11-29T0400`. It publishes no result and the package stays open (Refs #569).

- A level where a memory guard of any process refused a session or never started one (`refused N (` of the end of run guard line, N above 0) is `memory_bound`, never passes, and its cell reads "memory bound" in the summary.
- Every session_rate and concurrency level records the guard lines of each process and the memory per held session side (available at the start, less the least available, over the peak live sides); the summary prints them.
- `--refine PREV_OUTDIR` runs rungs between the best sustained and the first failed level of session_rate and concurrency of each backend until adjacent rungs are at most 10% apart. The deciding run is two steps: `--preset trn31 --sustain 0`, then `--preset trn31 --refine OUT1` (about 1 h 14 min and, depending on the rungs, about 16 to 35 minutes).
- The comparison with tier T1 states the memory that 2,000,000 held sessions need at the measured cost per side.

### Shared page notes

- Testing page, row `lint-qa-bench`, `test-qa-bench`: the QA-06 tests now also cover `memory_bound`, the memory per side and `--refine`. No Module-Development.md entry: nothing here changes how a module is written.
