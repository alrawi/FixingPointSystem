# The agent of 1.2.0 with the script of 1.0 and 1.1

A comparison of two builds, and no gate result. It answers one question: did the response time and the other changes of 1.2 cost speed or memory? They cost no speed, and an open session needs a little less memory.

| Run | 1.1.1, 2026-12-26 | 1.2.0, 2026-12-27 |
|---|---|---|
| New sessions a second, held for 120 s | 100,040 | 100,038 |
| Concurrent sessions, held for 60 s | 2,000,000 | 2,000,000 |
| Memory for each side of an open session | 12.06 KiB | 11.80 KiB |
| Throughput, both directions added, 16 flows | 15.31 Gbit/s | 15.24 Gbit/s |
| 64 flows | 17.89 Gbit/s | 17.86 Gbit/s |
| 256 flows | 17.85 Gbit/s | 17.86 Gbit/s |

No session failed. The files of 1.1.1 are in [the comparison of 1.1.0 and 1.1.1](../2026-12-26-fps-qa06-v1.1.1/README.md). The computer and the script are the same.

## The same comparison, three runs each

Single runs on two days can hide a difference of 1%. So the two versions also ran by turns on one day, with the clock source `tsc`.

| Run | 1.1.1 | 1.2 | Difference of the medians |
|---|---|---|---|
| 139,800 new sessions a second for 60 s, achieved | 139,853 to 139,862 | 139,863 to 139,865 | 0.0% |
| The same, CPU busy | 86.3% to 86.9% | 86.4% to 86.7% | -0.1 points |
| Throughput with 64 flows | 17.86 to 17.93 Gbit/s | 17.87 to 17.94 Gbit/s | 0.0% |
| Throughput with 16 flows | 15.02 to 15.05 Gbit/s | 15.03 to 15.13 Gbit/s | +0.3% |
| Memory for each side of 2,000,000 open sessions | 11.92 to 11.94 KiB | 11.57 to 11.69 KiB | -2.1% |

All rows but the last compare the shipped 1.1.1 with a build of 1.2 from before the repair of the memory (69f55e63), which needed 2.1% more than 1.1.1. The last row compares two builds against glibc, v1.1.1 and 06633d5d, after the repair. [The log entry](../../../../docs/wiki/log/2026-12-27T1910-ingest-bug-1036-memory.md) says what the memory of an open session depends on.

- **Agent.** The static musl build with jemalloc of `release.yml`, dry run of 0d32d753, sha256 `901ad7529c673b7970aa31ef5f481ffdfafbb08fe12e635092fba621d9d20313`. The release file is built again from the tag, with the same engine source.
- **Runs.** `warm` is a discarded run ([#891](https://github.com/alrawi/FixingPointSystem/issues/891)).
- **Not covered.** The kernel backend, two agents, a device under test, and runs longer than 120 s.
- **Removed from the files.** The MAC addresses, bus addresses, and firmware of the ports, the CPU model, and the home directory. The metrics of every run are unchanged.
