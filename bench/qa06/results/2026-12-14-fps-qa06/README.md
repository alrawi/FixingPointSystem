# 2026-12-14-fps-qa06: INTERIM QA-06 result

**INTERIM.** Published by `bench/qa06/publish.py`. Issue #569 stays open.

## Runs

- kernel: recorded 2026-12-14T08:17:17Z, commit `b4426cc8319bafd07b8fc6af2ae39f7d9ce5be37`,
  argv `qa06.py /home/fps/qa-pass2 --agent /home/fps/tgt-close/release/fps-agent --preset trn31 --refine /home/fps/qa-pass1`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-44-generic).
- af_xdp: recorded 2026-12-14T08:40:00Z, commit `b4426cc8319bafd07b8fc6af2ae39f7d9ce5be37`,
  argv `qa06.py /home/fps/qa-pass2 --agent /home/fps/tgt-close/release/fps-agent --preset trn31 --refine /home/fps/qa-pass1`,
  host fps-qa06 (8 vCPU, kernel 7.0.0-44-generic).

Published at commit `3e4316901ce23d3de9c8abee1ca710aea58e33b2` of the checkout.

## Caveats

- This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.
- Measured on 8 vCPU; tier T1 is defined for 16 vCPU and nothing is scaled.
- Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.
- A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.
- kernel concurrency (one_worker) is still the top of its ladder: the compared level is no limit, and the row has no ratio and no verdict.
- af_xdp concurrency (one_worker) is still the top of its ladder: the compared level is no limit, and the row has no ratio and no verdict.
- af_xdp session_rate 169400 is offer bound: the client started 86.6% of the planned sessions.
- af_xdp session_rate 186340 is offer bound: the client started 79.5% of the planned sessions.
- af_xdp session_rate 186340 repeat 2 is offer bound: the client started 81.4% of the planned sessions.
- af_xdp session_rate 186340 repeat 3 is offer bound: the client started 81.4% of the planned sessions.
- kernel: 18 of 96 levels did not pass.
- af_xdp: 17 of 111 levels did not pass.

## Files

- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.
- `summary.md`, `summary.json`: the two backends against each other and against tier T1.
- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm), the levels that a refining pass carried from its first pass included.
- `hold/<backend>/`: the hold runs at the compared session rate level, with their plans, their agent logs and their snapshot lines (`.jsonl.gz`).
- `overload/<backend>/`: the runs with the overload step, if any, in the same form.

## Reading of record (vetting of 2026-12-14)

This run is the deciding run of TRN-31 and the closing run of TRN-41 (`docs/wiki/log/2026-12-14T1100-decision-qa-06-closing-run-trn-31-rule-met-trn-41-level.md`). Rule C is met and not mixed: in the hold runs (three of 120 s and one of 600 s) AF_XDP held 154,000 sessions per second and the kernel backend 90,000 (its 100,000 fell in the third run of 120 s), ratio 1.71 by levels and by completed rates. Concurrency 308,442 in every repeat (above 277,598), throughput 22.59 Gbit/s with `handoff_dropped` 0, no AF_XDP agent killed; the throughput ratio of 0.33 is the gap that the rule accepts. A fifth run at 154,000 (1,800 s, `../2026-12-14-fps-qa06-after/`) fell in second 19, so TRN-41 states 140,000 as its level of record (`../2026-12-14-fps-qa06-after2/`: three runs of 120 s, 600 s and 1,800 s held; the overload step did not return within 15 s). The rows with one worker are below those of 2026-11-29 on session rate for both backends (kernel 19,997 against 24,942, AF_XDP 15,004 against 24,489). The marks INTERIM above are the wording of `publish.py`; this directory is the QA-06 result of record.
