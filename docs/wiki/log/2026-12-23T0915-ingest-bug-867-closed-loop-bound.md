## [2026-12-23] ingest | BUG-867: a closed loop behind its target takes at most 1,024 starts in one pass

The TCP client loop of `fps-runtime` started every missing session of a concurrency objective in one drain, with no task polled until the last start was spawned. It now takes at most 1,024, yields, and takes the next ones. The missing sessions stay due, and rate objectives are unchanged. `fps-agent run` writes `fps-agent: closed loop bounded passes N`. Engine and Agent are updated.

Measured in the test of a step to 20,000 on the in memory transport: without the bound no session had been polled at the last start, with it about 1,100 had been polled and 165 had ended. One yield polls at most 61 tasks of the `LocalSet`, so the bound lets open sessions run but does not keep the starts at the pace of the polls.

## Shared page notes

none
