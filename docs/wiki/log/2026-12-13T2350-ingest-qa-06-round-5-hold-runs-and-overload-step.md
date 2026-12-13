## [2026-12-13] ingest | QA-06 round 5: hold runs, overload events, offer bound, overload step

QA-06 round 5 changed `bench/` only, from the last acceptance item of QA-06 (vetting of 2026-12-13) and the closing conditions of TRN-41 of the same day. It publishes no result and the package stays open (Refs #569).

- At the compared session rate level each backend makes three hold runs of 120 s and one of 600 s (`--sustain 120,120,120,600`, set by `--preset trn31`), stops a level at its first run that is not held, and steps down the measured rungs as round 4 does.
- A run is not held when the server side completes below 90% of the offered rate in three seconds in a row of the steady phase (read from the snapshot files), or on AF_XDP when a `stack second` line counts a SYN dropped at a full backlog. The summary lists the seconds below 90%, the longest row and the hub resets at a full queue of every hold run, and marks a level whose client started below 97% of the planned sessions as offer bound.
- The AF_XDP session rate ladder has rungs up to 140,000 before the extensions. `--overload-step` runs the overload step of TRN-41 as plan phases and checks that every second from 15 s after the step completes at least 90% of the level. The runner accepts the agent flag `lane-timer-slack-ns`, and `publish.py` publishes the hold runs under `hold/` and the overload step under `overload/`.

### Shared page notes

- Testing page, row `lint-qa-bench`, `test-qa-bench`: the QA-06 tests now also cover the hold runs, the overload event rule, offer bound and the overload step. No Module-Development.md entry: nothing here changes how a module is written.
