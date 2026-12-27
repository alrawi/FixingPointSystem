# The agent of 1.1.1 with the script of 1.0 and 1.1

A comparison of two builds, and no gate result. It answers one question: did the repairs of 1.1.1 cost speed? They did not.

| Run | 1.1.0, 2026-12-25 | 1.1.1, 2026-12-26 |
|---|---|---|
| New sessions a second, held for 120 s | 100,038 | 100,040 |
| Concurrent sessions, held for 60 s | 2,000,000 | 2,000,000 |
| Throughput, both directions added, 16 flows | 15.31 Gbit/s | 15.31 Gbit/s |
| 64 flows | 17.86 Gbit/s | 17.89 Gbit/s |
| 256 flows | 17.81 Gbit/s | 17.85 Gbit/s |

No session failed. The files of 1.1.0 are in [the comparison of 1.0 and 1.1](../2026-12-25-fps-qa06-v1.1/README.md), which also describes the runs and their commands. The computer and the script are the same.

- **Agent.** The static musl build with jemalloc of `release.yml`, dry run of 7b90b23b, sha256 `1bc85aa9e3f6468391bfb545755b51d5e870d232c7ee3431fd5a47e63d5e1e88`. The dry run of 360e550c gave the same file. The release file is built again from the tag, with the same engine source.
- **Runs.** One each, so a difference of this size says nothing. `warm` is a discarded run ([#891](https://github.com/alrawi/FixingPointSystem/issues/891)).
- **Not covered.** The kernel backend, two agents, a device under test, and runs longer than 120 s.
- **Removed from the files.** The MAC addresses, bus addresses, and firmware of the ports, the CPU model, and the home directory. The metrics of every run are unchanged.
