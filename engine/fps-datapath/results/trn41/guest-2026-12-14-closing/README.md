# TRN-41 and QA-06: the closing run of 2026-12-14 and the runs after it, on the guest (provisional)

**Provisional.** The raw files are on the guest fps-qa06 and are not in this commit, because the laptop's sign-in was stale when they were to be copied. Each directory has a list of every file (`<dir>.SHA256SUMS.raw` in the guest's home); the SHA-256 of each list anchors the files that land later. The QA-06 closing run is published with `bench/qa06/publish.py` into its own directory under `bench/qa06/results/`, and the runs after it as `<label>-after` and `<label>-after2`, never joined.

All runs: fps-qa06 (8 vCPU), main `b4426cc8`, `fps-agent` built once at that head (`~/tgt-close`), no agent flag unless named, `steal.sh` running, no build during the runs.

| Guest directory | What | Files | SHA-256 of the list |
|---|---|---|---|
| `~/qa-reh` | rehearsal (not a result): `--benchmarks none --sustain 20,20,20,120 --sustain-level 100000 --overload-step` | 44 | `5a6c351a0e39cc6cddf0fe73932c2ef326ee9df71260e69291399d8ad50cfb2f` |
| `~/qa-pass1` | closing run step 1 (`--preset trn31 --sustain 0`) | 607 | `916b4dcc4507a0c5f80e0536b3ea34cf1b849b6f0fb081db10cae9f7e8843f23` |
| `~/qa-pass2` | closing run step 2 (`--preset trn31 --refine`) with the hold runs | 224 | `30815705575b186e68b72126affb7578d56e0ee32ecf817c0c19cfd16133228a` |
| `~/qa-after` | 1,800 s at 154,000 (fell in second 19) | 11 | `641eb5ca55f23ab7c8fa398efba1c93498d9dcdd64febd5c449f7126c9587e4f` |
| `~/qa-fail169` | 60 s at 169,400 | 11 | `8956af3495308203445b05e7327b8cc45aadd47f66c3c76beb1e8d882292e652` |
| `~/qa-fail169-threads` | `threads.sh` and perf of that run | 5 | `d558322a4bed5589d8744a6278f3e1fdc4fbf422d844f14c6e128dbf6c74d80a` |
| `~/qa-perf154` | 60 s at 154,000 for the perf split | 11 | `3d68a20d658f8d8e5e0db3b5f46018434749aa4beceb2b9e5344e380e423fb65` |
| `~/qa-perf154-threads` | `threads.sh` and perf of that run | 5 | `695701c690b4905e72d244d2504ed88e3f1eda0c08b718556c3d5f6970d19ae4` |
| `~/qa-warm` | discarded 60 s at 90,000 before the runs at 140,000 | 11 | `af3d8d3ea8aee3c132480b8d1cbe2f61596087d73ae3b576fe6803c9687df8a2` |
| `~/qa-after2` | one invocation at 140,000: 3 x 120 s, 600 s, 1,800 s, overload step | 26 | `8e478a832ca83df6fe45d39da95cec0d5262f3ccbb29489c3cebdf9aca11f6bc` |
| `~/qa-diag` | diagnostic session of closing condition (5), nine overload steps | 125 | `bc5060348c8e3927eb4e7d6903996fef3b408f8998f6fdaaf78c9fe573779c69` |

## Closing run (summary.md of step 2)

| Benchmark | Kernel | AF_XDP | AF_XDP / kernel |
|---|---|---|---|
| throughput, Gbit/s | 68.64 | 22.59 | 0.33 |
| session rate, held in 3 x 120 s and 600 s | 90,000 (100,000 fell in its third run, 16.2% failed) | 154,000 (0 seconds below 90%) | 1.71 |
| concurrency, sessions | 282,843 | 308,442 | 1.09 |
| TLS, handshakes per second | 18,885 | 19,141 | 1.01 |

Compared session rate levels: kernel 100,000 (first unpassed 110,000), AF_XDP 154,000 (first unpassed 169,400). No level offer bound, no level failed for a reason of the setup. Rows with one worker: throughput 18.55 against 5.57, session rate 19,997 against 15,004 (both below 2026-11-29), TLS 2,917 against 2,918.

## After the closing run

- 1,800 s at 154,000: fell in second 19 and stayed down (14,697 completed per second, 90% failed, 1.14M hub resets, 18.3M SYNs dropped at a full backlog).
- 60 s at 169,400: fell within 10 s. Perf split: session layer 29.6%, kernel other 25.5%, own stack 14.0%.
- 60 s at 154,000 with perf: passed. Perf split: kernel other 35.1%, session layer 17.1%, other 11.6%, own stack 10.5%, scheduler and locks 8.3%, handoff 5.4%, hub 2.8%.
- One invocation at 140,000: held 3 x 120 s (140,022, 139,874, 140,020), 600 s (140,017) and 1,800 s (140,017) with 0 seconds below 90%; the overload step did not return within 15 s (37 of 44 seconds below 90%, back at about 52 s). Level of record 140,000.

## Diagnostic session (closing condition 5)

| Run | Returned | Seconds below 90%, of 44 | Least share | Hub resets at a full queue | SYNs dropped at a full backlog | Guard refusals | Back at 90% for good |
|---|---|---|---|---|---|---|---|
| r1-A | no | 41 | 0.06 | 1,036,114 | 18,204,145 | 1,604,723 (peak live 359,607) | 56 s after the step |
| r1-F | yes | 0 | 0.99 | 0 | 0 | 0 (peak live 3,171) | never below |
| r1-L | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r2-F | yes | 0 | 0.99 | 0 | 0 | 0 (peak live 3,184) | never below |
| r2-L | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r2-A | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r3-L | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r3-A | yes | 0 | 0.99 | 0 | 0 | 0 | never below |
| r3-F | no | 44 | 0.47 | 1,068,794 | 13,369,701 | 482,037 (peak live 359,099) | not within the load |

Verdicts are the `overload_step` field that the runner wrote in each `af_xdp.json`; a recomputation from the snapshot files agrees. Exit codes: 1 for r1-A and r3-F, 0 for the others; no process ended from a signal. See `docs/wiki/log/2026-12-14T1240-decision-trn-41-syn-timeout-not-named-step-falls-3-of-7.md`.
