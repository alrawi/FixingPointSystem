## [2026-12-23] ingest | BUG-765: the memory guard no longer counts inactive page cache as used

The cgroup headroom of the agent was the limit less the usage, which includes the page cache. In a container with a memory limit, a filled cache put the headroom under the floor and the guard refused sessions with memory pressure. The headroom now leaves out `inactive_file` (v1 `total_inactive_file`) of `memory.stat`, read only when the raw headroom is under the floor, and always at the start of a guard, so a run that starts beside a full cache also gets its budget.

Reproduced and fixed on cgroup v1: in a 320 MiB cgroup with 317 MiB of inactive file pages, main's arithmetic refused 15 of 16 session sides and derived 0 MiB of available memory for a new guard; with the fix all 16 are admitted and a new guard sees 317 MiB. cgroup v2 was not run.

## Shared page notes

Testing page: `engine/fps-agent/tests/memory_cgroup.rs` needs root and a memory cgroup, and skips with a message without them, so CI does not run its body.
