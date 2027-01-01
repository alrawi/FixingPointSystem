# The agent of 1.3.0 with the script of 1.0 to 1.2

A comparison of two builds, and no gate result. It answers one question: did the changes of 1.3, such as the reasons of failed sessions, cost speed or memory? The differences are within 0.5%.

| Run | 1.2.0, 2026-12-27 | 1.3.0, 2027-01-01 |
|---|---|---|
| New sessions a second, held for 120 s | 100,038 | 100,039 |
| Concurrent sessions, held for 60 s | 2,000,000 | 2,000,000 |
| Memory for each side of an open session | 11.80 KiB | 11.83 KiB |
| Throughput, both directions added, 16 flows | 15.24 Gbit/s | 15.30 Gbit/s |
| 64 flows | 17.86 Gbit/s | 17.79 Gbit/s |
| 256 flows | 17.86 Gbit/s | 17.81 Gbit/s |

No session failed. The files of 1.2.0 are in [the comparison of 1.1.1 and 1.2.0](../2026-12-27-fps-qa06-v1.2.0/README.md). The computer, the script, and its copy of the module `http1` are the same.

- **One run each, on two days.** Such runs can hide a difference of 1%. The two versions did not run by turns this time.
- **Agent.** The static musl build with jemalloc of `release.yml`, dry run of 4676b3e8, sha256 `752cb91d590d6e4ec5a5176630ba90a4aa4ca8faf5ef91bc1fe38fed8c1470df`. The release file is built again from the tag, with the same engine source.
- **Runs.** `warm` is a discarded run ([#891](https://github.com/alrawi/FixingPointSystem/issues/891)).
- **Not covered.** The kernel backend, two agents, a device under test, and runs longer than 120 s.
- **Removed from the files.** The MAC addresses, bus addresses, and firmware of the ports, the CPU model, and the home directory. The metrics of every run are unchanged.
