# kvm-fps-qa06-8vcpu-run2: INTERIM QA-06 result

**INTERIM.** Published by `bench/qa06/publish.py`. Issue #569 stays open.

## Runs

- kernel: recorded 2026-11-29T07:19:01Z, commit `574d93ae49c20ee5e9a4f05ac2b5d34cbf7ca37e`,
  argv `qa06.py /tmp/qa06-pass2 --preset trn31 --refine /tmp/qa06-pass1`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-43-generic).
- af_xdp: recorded 2026-11-29T07:23:39Z, commit `574d93ae49c20ee5e9a4f05ac2b5d34cbf7ca37e`,
  argv `qa06.py /tmp/qa06-pass2 --preset trn31 --refine /tmp/qa06-pass1`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-43-generic).

Published at commit `574d93ae49c20ee5e9a4f05ac2b5d34cbf7ca37e` of the checkout.

## Caveats

- This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.
- Measured on 8 vCPU; tier T1 is defined for 16 vCPU and nothing is scaled.
- Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.
- A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.
- kernel: 6 of 65 levels did not pass.
- af_xdp: 11 of 66 levels did not pass.

## Files

- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.
- `summary.md`, `summary.json`: the two backends against each other and against tier T1.
- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm).

## Reading of record

This is the reading of record for the run of 2026-11-29. The vetting agent (Fable 5.2, under D13) agreed it; see `docs/wiki/log/2026-11-29T0830-decision-qa-06-deciding-run-rule-c-not-met.md`.

- **How to compare.** Take the highest level that passed in every repeat, with no exit from a signal and no `memory_bound` mark, and that holds for 120 s. Levels passed in only some repeats are context, not the comparison point.
- **Session rate.** AF_XDP passed 90k in 3 of 3 repeats. The kernel passed 100k in 3 of 3 (the top of its ladder in this directory) and 110k/115k in at least 2 of 3 (see `../2026-11-29-fps-qa06-kernel-session-rate`). The kernel's 121k level ended with the agent killed for memory. That level is no result (bug #772).
- **Over 120 s** (`steady120/`, the jsonl files are gzipped): the kernel held 100k with no failed sessions. AF_XDP offered 90k and achieved 33,019/s, with 63% of its sessions failed.
- **Concurrency** is equal at 308,442. **Throughput** for AF_XDP is 20.82 Gbit/s with `handoff_dropped` 0, against the kernel's 67.9 Gbit/s. No AF_XDP level ended from a signal.
- **Verdict.** The owner's rule C is not met on session rate. It is not a mixed result, so TRN-31 stays held. The next deciding run follows TRN-41, bug #772 and QA-06 round 4.

`../2026-11-29-fps-qa06-pass1` is the first pass that the refine pass in this directory built on.

- **The session rate row of `summary.md` is not the comparison of record.** It compares AF_XDP with a kernel level that is the top of its ladder (no limit) and is the best of any one repeat, so its "within 10%" is not a result. The kernel levels from 121,000 sessions per second up ended in killed agents (bug #772) and are in `../2026-11-29-fps-qa06-kernel-session-rate`. Use the comparison above, over 120 s.
