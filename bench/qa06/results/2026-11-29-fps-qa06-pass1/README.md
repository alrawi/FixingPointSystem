# kvm-fps-qa06-8vcpu-pass1: INTERIM QA-06 result

**INTERIM.** Published by `bench/qa06/publish.py`. Issue #569 stays open.

## Runs

- kernel: recorded 2026-11-29T06:25:37Z, commit `574d93ae49c20ee5e9a4f05ac2b5d34cbf7ca37e`,
  argv `qa06.py /tmp/qa06-pass1 --preset trn31 --sustain 0`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-43-generic).
- af_xdp: recorded 2026-11-29T06:41:29Z, commit `574d93ae49c20ee5e9a4f05ac2b5d34cbf7ca37e`,
  argv `qa06.py /tmp/qa06-pass1 --preset trn31 --sustain 0`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-43-generic).

Published at commit `a65fd9cd2fcbfcdc6679edac95c4c423696261e4` of the checkout.

## Caveats

- This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.
- Measured on 8 vCPU; tier T1 is defined for 16 vCPU and nothing is scaled.
- Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.
- A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.
- kernel: 4 of 57 levels did not pass.
- af_xdp: 7 of 57 levels did not pass.

## Files

- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.
- `summary.md`, `summary.json`: the two backends against each other and against tier T1.
- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm).

## Session rate row

The session rate row of `summary.md` in this directory is not the comparison of record: the first pass has no 120 s run, and the kernel passed the top of its ladder (100,000). Kernel levels above that ended in killed agents (bug #772) in `../2026-11-29-fps-qa06-kernel-session-rate`. The comparison of record is the reading in `../2026-11-29-fps-qa06/README.md`.
