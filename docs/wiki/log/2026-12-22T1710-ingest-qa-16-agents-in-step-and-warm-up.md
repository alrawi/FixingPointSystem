## [2026-12-22] ingest | QA-16: agents in step fail the multi agent stage, and stage t1 warms up first

The `multiagent` stage of Gate 3 now fails when two agents opened their TCP connections in step (the median distance of the n-th starts below one mean gap, for equal shares) or sent the same final counters (bug 875). The gate profile of stage t1 starts with one discarded warm up run of the 16 flow level. No exit criterion, bar, row, or waiver changes.

Judged locally with the captures of the workflow artifacts: run 51045238544 has ratios 0.15, 0.05 and 0.16 and run 51080424595 has 0.07, 0.06 and 0.10, both with equal final counters, so both fail. Run 51109132155 (PR #887) has 10.09, 21.46 and 12.45 with different counters, so it passes.

The files of the trial (`tests/gates/gate3/results/2026-12-22-fps-qa06-trial`) are unchanged. A report written from them with this code would fail: their multiagent run has the fault, their captures have no start files, and their t1 run has no warm up.

The warm up slot was tested with unit tests and a fake runner only. It was not run with AF_XDP by the package.

### Shared page notes

none
