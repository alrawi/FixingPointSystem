## [2026-12-13] ingest | QA-06 round 5: hold runs, overload events, offer bound, overload step

QA-06 round 5 changed `bench/` only, from the last acceptance item of QA-06 (vetting of 2026-12-13) and the closing conditions of TRN-41 of the same day. It publishes no result and the package stays open (Refs #569).

- At the compared session rate level each backend makes three hold runs of 120 s and one of 600 s (`--sustain 120,120,120,600`, set by `--preset trn31`), stops a level at its first run that is not held, and steps down the measured rungs as round 4 does.
- A run is not held when the server side completes below 90% of the offered rate in three seconds in a row of the steady phase (read from the snapshot files), or on AF_XDP when a `stack second` line counts a SYN dropped at a full backlog. The summary lists the seconds below 90%, the longest row and the hub resets at a full queue of every hold run, and marks a level whose client started below 97% of the planned sessions as offer bound.
- The AF_XDP session rate ladder has rungs up to 140,000 before the extensions. `--overload-step` runs the overload step of TRN-41 as plan phases and checks that every second from 15 s after the step completes at least 90% of the level. The runner accepts the agent flag `lane-timer-slack-ns`, and `publish.py` publishes the hold runs under `hold/` and the overload step under `overload/`.

### Shared page notes

- Testing page, row `lint-qa-bench`, `test-qa-bench`: the QA-06 tests now also cover the hold runs, the overload event rule, offer bound and the overload step. No Module-Development.md entry: nothing here changes how a module is written.

Vetting of 2026-12-13 (merge after fixes F1 to F3, applied). Readings fixed before the closing run:
- A hold run not held because no server second could be read is a setup failure; the step down it caused is not a limit of the backend, and the result returns to the vetting agent.
- The kernel arm reads seconds of 0.87 to 0.88 of the level in held runs (steps of 1/8 from one worker's counter landing across a snapshot), so its "seconds below 90%" is not 0 on a held run. If a kernel hold run is not held only by seconds between 0.80 and 0.90 that the neighbouring seconds make up, the kernel's compared level is taken as its held level; if the verdict differs between that level and the stepped-down one, the result is mixed and goes to the owner.
- The summary ratio is of completed rates; TRN-41 asks for the ratio of the two levels. Both are read; if they fall on different sides of 0.90 the result is mixed.
- An offer-bound mark at a compared or held level returns to the vetting agent. In the closing run, `seconds_read` of each hold run is checked to be its length less one.
- The run after (TRN-41 condition 4) is published on its own as `<label>-after`, never joined into the deciding directory.
