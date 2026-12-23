## [2026-12-23] ingest | AGT-33: fps-agent allocates with jemalloc on x86_64 Linux

The shipped agent is a static musl build, and the one lock of musl's allocator stopped it far below 100,000 sessions a second (#915). The binary now uses jemalloc 5.3.0 with decay times compiled in, says so in a start line, and bench/qa06 and stage t1 measure the shipped build ([Agent](../Agent.md), [Benchmarks](../Benchmarks.md)). The bytes per session side of the memory guard are still those measured before.

## Shared page notes

[Operations](../Operations.md), "Release workflow", add below the table of the artifacts, for the coordinator:

The agent links jemalloc on x86_64 Linux (AGT-33), so every machine that builds it needs `make` and a C compiler, and for the static build `musl-gcc` (`musl-tools`). The `ubuntu-24.04` runners and the pinned `rust` image hold `make` already. Build from inside the checkout: `.cargo/config.toml` holds the settings of jemalloc.
