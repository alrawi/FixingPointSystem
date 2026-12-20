## [2026-12-20] ingest | bug-839 open file limit of the kernel arm (524,288 sessions)

The concurrency stop at 524,288 live sessions is 2^20 descriptors (the runner NOFILE) over two sides, not a port or plan limit. The agent now raises RLIMIT_NOFILE for a kernel plan and refuses it with numbers when the host cannot; qa06 raises nr_open, file-max and NOFILE to 4,194,304.

### Shared page notes

none
