## [2026-12-23] ingest | BUG-867: a closed loop behind its target takes at most 1,024 starts in one pass

The TCP client loop of `fps-runtime` started every missing session of a concurrency objective in one drain, with no task polled until the last start was spawned. It now takes at most 1,024, yields until they have been polled (at most 64 yields), and takes the next ones. The missing sessions stay due, and rate objectives are unchanged. `fps-agent run` writes `fps-agent: closed loop bounded passes N`. Engine and Agent are updated.

One yield was not enough: it polls at most 61 tasks of the `LocalSet`, so about 1,100 of 20,000 sessions had been polled when the last one started. With the yields of a batch, the test of a step to 20,000 on the in memory transport sees every earlier batch connected before the next one starts. The test is decided by the client thread alone.

## Shared page notes

none
