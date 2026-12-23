## [2026-12-23] ingest | BUG-881: concurrency ramps of equal shares are in step, documented

A concurrency objective draws no arrival times, so equal shares open a ramp at the same moments, on the workers of one agent and across agents. Rate objectives draw Poisson arrivals from the seed of the agent and are not in step. No offset is added. Engine and rule 6 of the agent control protocol in `contracts/README.md` say it, and an `fps-sched` test pins it.

## Shared page notes

none
