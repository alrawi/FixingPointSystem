## [2026-11-29] ingest | QA-06 round 4: compared level, extended ladders, 120 s step down, publish

QA-06 round 4 changed `bench/` only, from the acceptance items added on 2026-11-29 and the decision entry `2026-11-29T0830`. It publishes no result and the package stays open (Refs #569); it closes on the first full run after round 4 and bug #772 that meets every item in one published directory.

- The level of a backend that the summary compares is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The refined rungs run as often as the ladders. The best of any one repeat is the range and is not compared.
- A session rate or concurrency ladder that a backend passes at its top rung is extended upward in the same run, in steps of at most 10% (at most 8 levels, `--max-extensions`), until a level that no repeat passed. A cell still at the top of its ladder, one worker rows too, is marked so and has no ratio and no verdict.
- The 120 s run of each backend is at its compared session rate level, steps down the measured levels when it fails (until one holds or three more have failed), and the summary shows the level each backend held for 120 s. The session rate ratio and verdict come from those levels, and a backend with none has no verdict.
- `publish.py` publishes the agent logs of the levels that a refining pass carried, the 120 s runs with their gzipped snapshot files, and joins the records of one backend from two runs of one commit. `--killed-bug N` names the bug at every killed level.
- The parser tolerates the `stack second` lines of TRN-41 and the fields that bug 772 adds to the memory guard line.
- The READMEs of the three 2026-11-29 result directories got the lines that were missing: bug #772 at every killed kernel level (supplementary directory) and the statement that the session rate row of their summaries is not the comparison of record.

### Shared page notes

- Testing page, row `lint-qa-bench`, `test-qa-bench`: the QA-06 tests now also cover the compared level over repeats, extended ladders, the 120 s step down, the joins and the carried logs of `publish.py`, and the tolerant agent log parser. No Module-Development.md entry: nothing here changes how a module is written.
