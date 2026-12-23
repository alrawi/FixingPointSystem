## [2026-12-23] ingest | BUG-911: the UDP closed loop takes at most 1,024 starts in one pass

The UDP client loop of `fps-agent` spawned every missing session of a closed loop before any was polled, as the TCP loop did before bug #867. It now has the same bound, the same yields (shared from `fps-runtime`), and the same log line ([Engine](../Engine.md#concurrency-objectives)).

## Shared page notes

none
