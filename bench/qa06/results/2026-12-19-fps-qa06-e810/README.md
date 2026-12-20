# 2026-12-19-fps-qa06-e810: INTERIM QA-06 result

**INTERIM.** Published by `bench/qa06/publish.py`. Issue #569 stays open.

## Setup of this session (coordinator, 2026-12-19)

- **Physical NICs.** The two ports of an Intel E810-XXV (ice, DDP package 1.3.43.0 loaded, 10G, 1 m DAC) passed through by VFIO to fps-qa06 on rtx4k-01, cabled through a switch in a VLAN of their own; `--client-if enp8s0np0 --server-if enp9s0np1`. Not the virtio ports of the earlier results.
- 8 vCPU (pinned to the host's P-cores 0-7), 32 GiB. 8 combined queues per port; the RDMA driver irdma was unloaded so `ethtool -L` could set them (it returned EBUSY while irdma was bound). The first 15 minutes at 4 queues were discarded and the session restarted.
- Agent main `4530a1e2`, which predates bug #828: both ports were set promiscuous by hand (`ip link set ... promisc on`) for the whole session. Both bound in XDP_MODE_ZERO_COPY.
- Published from the refine pass (pass 2 carries pass 1); the join refuses pass 1 and pass 2 together. Script `e810a.sh`, setup `e810a-setup.txt`, agent sha256 `e810a-agent.sha256`.
- **Read with care.** The throughput row is bound by the 10G link (both directions add to about 18.8 Gbit/s at most). The concurrency row is memory bound at 32 GiB. Held session rate: kernel 121,000/s, AF_XDP 204,974/s (1.69), each in three 120 s and one 600 s run; AF_XDP at 225,471 fell in its first hold run (75 seconds in a row below 90%, hub resets at a full queue, SYNs dropped at a full backlog).

## Runs

- kernel: recorded 2026-12-19T06:50:14Z, commit `4530a1e28cff33c287585c441f8d24b8c4fff819`,
  argv `qa06.py /home/fps/e810-pass2 --agent /home/fps/tgt-e810/release/fps-agent --preset trn31 --refine /home/fps/e810-pass1 --client-if enp8s0np0 --server-if enp9s0np1`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-48-generic).
- af_xdp: recorded 2026-12-19T07:08:47Z, commit `4530a1e28cff33c287585c441f8d24b8c4fff819`,
  argv `qa06.py /home/fps/e810-pass2 --agent /home/fps/tgt-e810/release/fps-agent --preset trn31 --refine /home/fps/e810-pass1 --client-if enp8s0np0 --server-if enp9s0np1`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-48-generic).

Published at commit `4530a1e28cff33c287585c441f8d24b8c4fff819` of the checkout.

## Caveats

- This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.
- Measured on 8 vCPU; tier T1 is defined for 16 vCPU and nothing is scaled.
- Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.
- A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.
- af_xdp session_rate (one_worker) is still the top of its ladder: the compared level is no limit, and the row has no ratio and no verdict.
- kernel concurrency (one_worker) is still the top of its ladder: the compared level is no limit, and the row has no ratio and no verdict.
- af_xdp concurrency (one_worker) is still the top of its ladder: the compared level is no limit, and the row has no ratio and no verdict.
- kernel session_rate 161051 is offer bound: the client started 90.9% of the planned sessions.
- kernel session_rate 161051 repeat 2 is offer bound: the client started 89.3% of the planned sessions.
- kernel session_rate 161051 repeat 3 is offer bound: the client started 90.4% of the planned sessions.
- af_xdp session_rate 248018 is offer bound: the client started 96.1% of the planned sessions.
- af_xdp session_rate 248018 repeat 3 is offer bound: the client started 95.8% of the planned sessions.
- af_xdp session_rate 225471 steady is offer bound: the client started 95.3% of the planned sessions.
- kernel: 12 of 97 levels did not pass.
- af_xdp: 9 of 120 levels did not pass.

## Files

- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.
- `summary.md`, `summary.json`: the two backends against each other and against tier T1.
- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm), the levels that a refining pass carried from its first pass included.
- `hold/<backend>/`: the hold runs at the compared session rate level, with their plans, their agent logs and their snapshot lines (`.jsonl.gz`).
- `overload/<backend>/`: the runs with the overload step, if any, in the same form.
