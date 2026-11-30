# TRN-41 guest runs, 2026-11-29 (second session)

These runs used commit f52d1fe2 (wp/TRN-41, with the coordinator's `stack lane` and `stack second` agent log lines). The guest was fps-qa06: 8 vCPUs, 16 GiB, virtio_net, native XDP in copy mode. Every run used forced AF_XDP, 8 workers, the memory guard at its default, and session_rate at 90,000/s.

| Run | Attempted | Failed | Peak live sides | Least available | Verdict |
|---|---|---|---|---|---|
| 120 s, repeat 1 | 11,028,574 | 0 | 870 | 14,602 MiB | pass |
| 120 s, repeat 2 | 11,028,574 | 0 | 914 | 14,721 MiB | pass |
| 120 s, repeat 3 | 11,028,574 | 4,462 | 53,465 | 12,789 MiB | pass |
| 600 s | 54,230,712 | 0 | 1,130 | 14,737 MiB | pass |

- `trn41-120/`, `trn41-600/`: the `bench/qa06/run.sh` output directories. They hold the agent logs with `stack second` lines, the plans, and the per-second snapshots (`.jsonl.gz`).
- `profile/`: `threads.sh` output. `threads.tsv` (per-thread CPU time and run-queue wait each second) covers 105 s of one agent process (the first 120 s run), not repeat 3. `perf-by-thread.txt` is empty: perf ran without root against a root agent, so there is no perf split.
- `t41-stat-*.txt`: `/proc/stat` before, between and after the runs, for steal time.
- `t41-120.log`, `t41-600.log`: the runner's output.

MAC addresses are removed. The coordinator's reading is in the PR #777 comment of 2026-11-29.
