# TRN-41 and QA-06: the closing run of 2026-12-14 and the runs after it, on the guest

The QA-06 closing run is published by `bench/qa06/publish.py` in `bench/qa06/results/2026-12-14-fps-qa06/` (step 2 with the hold runs; the levels that it carried from step 1 included), the run of 1,800 s at 154,000 in `bench/qa06/results/2026-12-14-fps-qa06-after/` and the invocation at 140,000 in `bench/qa06/results/2026-12-14-fps-qa06-after2/`, never joined. The other raw files are in `raw/` here: the rehearsal (`qa-reh`, not a result), the run of 60 s at 169,400 and its `threads.sh` files, the run of 60 s at 154,000 with perf and its `threads.sh` files, the discarded warm-up, the diagnostic session (`qa-diag`), and the scripts, exit codes, steal and run logs (`closelogs`), with MAC addresses replaced by `<removed>` and the jsonl gzipped. `SHA256SUMS` holds the guest's list of every raw file of each directory as the runs wrote it; the SHA-256 of each list is in the table below and was published before the files landed. The two `perf.data` files of the `threads.sh` directories stay on the guest; every other listed file matches its sum.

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

## File checks of the vetting of 2026-12-14 (done on the raw files)

- No process of any AF_XDP document of the day ended from a signal (exit codes 0 or 1 only: step 1, step 2, the run of 1,800 s at 154,000, the invocation at 140,000, the runs at 169,400 and 154,000, the nine diagnostic runs).
- `handoff_dropped` is 0 at every level (1,567 `stack second` lines of step 2 read it).
- The five hold runs at 140,000: the guard refused no session side (`refused 0` in each), peak live sides 1,636 to 3,016, least available memory 14,564 to 14,627 MiB, the process grew 152 to 185 MiB; the figures equal the ones read.
- No second below 90% before the step in any overload run at 140,000 (the invocation of the morning and the six A and F runs of the diagnostic session).
- The diagnostic logs read `tcp_rto_ms 1000 diagnostic 1` for F and `tcp_rto_ms 200 diagnostic 0` for A and L; the verdicts that the runner wrote equal the table.
- The ladder marks 169,400 and 186,340 offer bound (86.6% and 79.5 to 81.4% started); neither is a compared or held level.

## Cause statement of TRN-41 (parts 1 to 7 of the cause item)

1. **What the falls showed.** The falls of rounds 1 to 3 (repeat 3 at `f52d1fe2`, second 41 of the 100,000 run of AGT-32, second 30 of G0) were the stack lock held by the lane pass with the accept, connect and session callers waiting behind it (`../guest-2026-11-29b/`, `../guest-2026-11-30-r3/`, `docs/handoff/TRN-41.md` round 2 and 3). The order of the accept wait of the hub and the accept queue inside the second of those falls was never measured; the first event times exist only from step 1 of round 4.
2. **What removed them.** Change 2 (#793, the send outside the lock) removed the fall of 60 s at 100,000 by the rule of 18 runs (`../guest-2026-12-13-s1/`: 18 of 18 with no fall). After the spin default of 64 (#802) the ladder at main held 105,000 to 140,000 in 18 of 18 runs of 60 s (`../guest-2026-12-13-l64/`), and the closing run held 154,000 in three runs of 120 s and one of 600 s.
3. **Other places of the summary.** Change 3 (receive without the lock) lowered the lock figures and slowed the sessions (`../guest-2026-12-13-c3/`, `../guest-2026-12-13-st3/`); the cache line suspect closed with no layout change; the spin and sleep of the lane (step 2, step 4, `../guest-2026-12-14-s4/`) change the latency and not the level. The NIC queues, the memory guard below its budget and the kernel side of the copy mode were not measured as causes.
4. **Episodes that did not fall.** The resets at 120,000 with spin 256 at `a77f02e4` (one of six runs: the hub queue at its cap of 1,024 during a pass of 60 to 66 ms, no fall); the tail episode of pair 3 of the idle sleep diagnostic (main, p99.9 30 ms, no fall); the tail of B10 in round 2 at 100,000 in step 4 (p99.9 39.6 ms, a flag of an unmerged head, no fall).
5. **The limit on the guest.** The first level that not every repeat passed is 169,400 (the client started 86.6% of its planned sessions there). In the run of 60 s at that level with `threads.sh` the fall is complete by second 10: passes of 142 ms, SYNs dropped at a full backlog, hub resets at a full queue; the perf split is session layer 29.6%, kernel other 25.5%, own stack 14.0%.
6. **The fall at 154,000** (second 19 of the run of 1,800 s). On one monotonic clock: waits above 2 ms for a stack lock on lanes 6, 0 and 5 at .440 to .478 s of second 18 (one wait on lane 7 in second 17), the hub's first delay above 10 ms at .479, the first accept queue above 256 at .498 and on all eight lanes by .520, the first pass above 16 ms at .596. The hub was busy 0.94 to 0.95 s a second in seconds 16 to 18 and 1.00 from second 19, its queue at 1,024. The rate did not return while the load lasted: 18.3M SYNs dropped, 1.14M hub resets, the process grew 12.7 GB and the guard refused 247M session sides. Steal was 0.1% over the run.
7. **The fall at the step** (the invocation at 140,000, and r1-A and r3-F of the diagnostic session). In the step of the morning the order is the same: lock waits from .877, the hub's delay at .951 (74 ms after the first wait; 39 ms at 154,000), the first accept queue at .981 (30 ms after the hub; 19 ms at 154,000), all lanes by 1.020, the first pass above 16 ms at 1.001. The hub was busy 0.91 to 0.93 before the step. Stated, for the falls whose first event times were read (154,000 and the step of the morning): the long pass of a lane starts neither fall, the hub is late before a queue forms, and the one thread of the hub is the part with the least room on this guest. The first event times of r1-A and r3-F are in their logs under `raw/qa-diag/` and were not ordered here. Not stated: that the lock waits cause the hub's delay (waits above 2 ms stand alone in seconds 31 and 33 of the step run, which held). What decides whether a step starts the fall, and why a fall lasts 52 s or longer, are carried by bug #815.
