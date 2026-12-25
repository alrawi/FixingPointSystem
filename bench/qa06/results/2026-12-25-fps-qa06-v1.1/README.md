# The agents of 1.0 and 1.1 with the same script

A comparison of two builds, and no gate result. It answers one question: did the changes of version 1.1 cost speed? They did not.

| Run | 1.0, 2026-12-24 | 1.1, 2026-12-25 |
|---|---|---|
| New sessions a second, held for 120 s | 100,040 | 100,038 |
| Concurrent sessions, held for 60 s | 2,000,000 | 2,000,000 |
| Throughput, both directions added, 16 flows | 15.33 Gbit/s | 15.31 Gbit/s |
| 64 flows | 17.85 Gbit/s | 17.86 Gbit/s |
| 256 flows | 17.86 Gbit/s | 17.81 Gbit/s |

No session failed.

- **Where.** fps-qa06, a KVM guest with 16 vCPUs and 125.8 GiB, kernel 7.0.0-48-generic, two E810 ports at 10G, one AF_XDP agent with both sides.
- **Agents.** Static musl builds with jemalloc, made by `release.yml`. 1.0, the file of the release: sha256 `2d0096e04aaa7ab0b1486020c72baa424c1f9d5fd4c7d9c8e564008878b5ecd9`. 1.1: the dry run of 02c67a74, sha256 `a3253a4e8d4b08b398934cf6604b5153025fca92cef40dbd34d47a457c518ea8`. The release file of 1.1 is built again from the tag, with the same engine source, and can have another hash.
- **Runs.** One each, so a difference of this size says nothing. `warm` is a discarded run, because the first level after an idle time is slower ([#891](https://github.com/alrawi/FixingPointSystem/issues/891)). `thr` is the throughput ladder, `rate` holds 100,000 a second, `conc` holds 2,000,000. The commands are `bench/qa06/run.sh` with `--backends af_xdp --max-extensions 0` and `--benchmarks throughput`, `--benchmarks none --sustain-level 100000 --sustain 120`, or `--benchmarks concurrency --levels concurrency=2000000 --steady 60`.
- **Not covered.** The kernel backend, two agents, a device under test, and runs longer than 120 s. The [run of record of 1.0](../../../../tests/gates/gate3/results/2026-12-23-fps-qa06-shipped-build/README.md) has three runs of each row and a hold of 600 s.
- **Removed from the files.** The MAC addresses, bus addresses, and firmware of the ports, the CPU model, and the home directory. The metrics of every run are unchanged.
