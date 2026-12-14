# 2026-12-14-fps-qa06-after2: INTERIM QA-06 result

**INTERIM.** Published by `bench/qa06/publish.py`. Issue #569 stays open.

## Runs

- af_xdp: recorded 2026-12-14T11:14:05Z, commit `b4426cc8319bafd07b8fc6af2ae39f7d9ce5be37`,
  argv `qa06.py /home/fps/qa-after2 --agent /home/fps/tgt-close/release/fps-agent --backends af_xdp --benchmarks none --sustain 120,120,120,600,1800 --sustain-level 140000 --overload-step`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-44-generic).

Published at commit `3e4316901ce23d3de9c8abee1ca710aea58e33b2` of the checkout.

## Caveats

- This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.
- Measured on 8 vCPU; tier T1 is defined for 16 vCPU and nothing is scaled.
- Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.
- A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.
- af_xdp session_rate 140000 overload is offer bound: the client started 95.2% of the planned sessions.
- af_xdp: the run with the overload step at 140,000 did not return.
- af_xdp: 1 of 6 levels did not pass.
- No kernel document: the kernel backend is not measured in this result.

## Files

- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.
- `summary.md`, `summary.json`: the two backends against each other and against tier T1.
- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm), the levels that a refining pass carried from its first pass included.
- `hold/<backend>/`: the hold runs at the compared session rate level, with their plans, their agent logs and their snapshot lines (`.jsonl.gz`).
- `overload/<backend>/`: the runs with the overload step, if any, in the same form.
