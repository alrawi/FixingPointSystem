## [2026-11-30] ingest | AGT-32 the agent shows which thread falls behind and takes the lane and stack settings as flags

AGT-32 adds the figures that the next guest run needs to name the thread that falls behind at 90,000 sessions per second, and the flags that change one lane or stack setting at a time. It changes no default and no behavior (decision of 2026-11-29, TRN-41 round 2).

- **Every second.** `fps-agent run` writes one `stack second` line for every second of a forced AF_XDP run. The schedule advances from its own value (`next_stack_after`), so a tick that came early no longer skips a line.
- **Passes.** The line adds `passes` next to `busy_passes`.
- **Threads.** The line adds `_threads`, `_cpu_ns`, `_runq_wait_ns` and `_slices` for the hub thread (`hub_`), the server workers (`sworker_`) and the client workers (`cworker_`). The main thread reads `/proc/self/task` by thread name once a second (`threads.rs`). No task runs on a worker runtime and `fps-runtime` does not change.
- **Hub.** `transport.rs` counts `hub_routed`, `hub_reset_queue_full`, `hub_reset_no_call` (totals), and `hub_queue_depth_max`, `hub_lag_max_us` (maxima of the second), and reports `hub_busy_ns` from the runtime metrics. The lag comes from a task on the hub runtime that sleeps 1 ms in a loop.
- **Flags.** `fps-agent run` takes `--lane-spin-passes`, `--lane-idle-sleep-us`, `--tcp-backlog`, `--tcp-rto-ms` and `--lanes` (`backend::Tuning`). Each default is read from `DatapathConfig::default` and `OwnConfig::default`, a test compares the settings of no flag with those of main, and a flag on the kernel backend is refused. The run logs `fps-agent: stack settings ... diagnostic 0|1` at its start. `--tcp-rto-ms` sets `rto_us` only (the SYN and SYN-ACK timeout), not `min_rto_us`.
- **Reader.** `engine/fps-agent/tests/host/first_mover.py` prints which figure passed its threshold first before `server_accept_queued` rose.
- The guest run (120 s at 90,000 with no flag, then 60 s at 100,000) is the coordinator's host test, see `docs/handoff/AGT-32.md`.

### Shared page notes

- `bench/qa06` (the coordinator's part of the same pull request): the exact change, with its test, is under "Shared page notes" in `docs/handoff/AGT-32.md`. In short: a repeatable `--agent-flag NAME=VALUE` that is passed to every AF_XDP agent process, records `agent_flags` and `diagnostic: true` in the result document, and makes the report, the summary and `publish.py` treat the run as never compared and never published.
- Testing page: add `engine/fps-agent/tests/stack_second.rs` (the loop of `fps-agent run` on in memory queues, no root) to the list of agent tests, and `engine/fps-agent/tests/host/test_first_mover.py` (`python3 -I -m pytest`, not run by CI).
- Workflows: no change. Module-Development "Watch out for": nothing, no module interface changes.
- Coding Standards: nothing.
