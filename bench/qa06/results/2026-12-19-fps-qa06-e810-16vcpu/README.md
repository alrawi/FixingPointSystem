# 2026-12-19-fps-qa06-e810-16vcpu: INTERIM QA-06 result

**INTERIM.** Published by `bench/qa06/publish.py`. Issue #569 stays open.

## Setup of this session (coordinator, 2026-12-19)

- **Physical NICs.** As `../2026-12-19-fps-qa06-e810/`: the two E810 ports (ice, DDP loaded, 10G) through VFIO and a switch; `--client-if enp8s0np0 --server-if enp9s0np1`.
- **16 vCPU (tier T1's count), 128 GiB.** vCPUs 0-7 pinned to the host's P-cores (5.5 GHz) and 8-15 to E-cores (4.7 GHz); the emulator on host CPUs 16-23. 16 combined queues per port; irdma blacklisted.
- Agent main `a71c4bf7`, with bug #828 fixed: the agent holds promiscuous mode itself; nothing was set by hand (flags 0x1003 before the session, `e810b-setup.txt`).
- Published from the refine pass. Script `e810b.sh`, agent sha256 `e810b-agent.sha256`.
- **Read with care.** Throughput is bound by the 10G link. Held session rate: kernel 146,410/s, AF_XDP 186,340/s (1.27); short runs pass to 194,871 (kernel) and 248,018 (AF_XDP) in every repeat. AF_XDP holds less at 16 vCPU than at 8 (204,974): its hold runs at 248,018 and 204,974 fell with hub resets at a full queue and SYNs dropped at a full backlog. Concurrency: AF_XDP passes 440,000 and fails at 484,000 (32 to 37% failed, SYNs dropped at a full backlog in every lane), which it passed at 8 vCPU; the kernel passes 484,000 and stops at about 524,000 sessions at 532,400 on both repeats (2^19 = 524,288), a limit of the test setup still to be found. Both are filed as bugs.

## Runs

- kernel: recorded 2026-12-19T12:43:39Z, commit `a71c4bf7c123378022e981ab520c06e4aeaf4336`,
  argv `qa06.py /home/fps/e810b-pass2 --agent /home/fps/tgt-e810b/release/fps-agent --preset trn31 --refine /home/fps/e810b-pass1 --client-if enp8s0np0 --server-if enp9s0np1`,
  host fps-qa06 (16 vCPU, kernel 7.0.0-48-generic).
- af_xdp: recorded 2026-12-19T13:06:29Z, commit `a71c4bf7c123378022e981ab520c06e4aeaf4336`,
  argv `qa06.py /home/fps/e810b-pass2 --agent /home/fps/tgt-e810b/release/fps-agent --preset trn31 --refine /home/fps/e810b-pass1 --client-if enp8s0np0 --server-if enp9s0np1`,
  host fps-qa06 (16 vCPU, kernel 7.0.0-48-generic).

Published at commit `a71c4bf7c123378022e981ab520c06e4aeaf4336` of the checkout.

## Caveats

- This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.
- Measured on 16 vCPU; tier T1 is defined for 16 vCPU and nothing is scaled.
- Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.
- A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.
- kernel concurrency (one_worker) is still the top of its ladder: the compared level is no limit, and the row has no ratio and no verdict.
- af_xdp concurrency (one_worker) is still the top of its ladder: the compared level is no limit, and the row has no ratio and no verdict.
- kernel session_rate 194871 steady is offer bound: the client started 93.7% of the planned sessions.
- kernel: 11 of 111 levels did not pass.
- af_xdp: 12 of 119 levels did not pass.

## Files

- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.
- `summary.md`, `summary.json`: the two backends against each other and against tier T1.
- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm), the levels that a refining pass carried from its first pass included.
- `hold/<backend>/`: the hold runs at the compared session rate level, with their plans, their agent logs and their snapshot lines (`.jsonl.gz`).
- `overload/<backend>/`: the runs with the overload step, if any, in the same form.
