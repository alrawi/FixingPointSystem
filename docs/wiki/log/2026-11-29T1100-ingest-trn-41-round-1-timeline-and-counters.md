## [2026-11-29] ingest | TRN-41 round 1: the timeline of the 120 s run, the counters, the test without root

Issue #774. Round 1 reads the committed files of the QA-06 run of 2026-11-29 and finds that the AF_XDP rate at 90,000 per second falls at the ninth second of the steady phase (snapshot 11, 07:21:45, 64% completed), with the accepted sessions of the server side and the live sessions as the first counters to move, that it recovers by itself after 47 s and falls again 18 s later, and that the last 45 s end with every accept refused by the memory guard while only about 1,800 sessions are live. The own stack alone does not reproduce the fall on memory ports (flat state for 130 s at the rate of a lane, 59 port counter wraps with no conflict, a 1 s stall recovers). The package adds the counters that the timeline lacks to `HostCounters`, `OwnStats`, `LaneStats` and `Monitor`, a test without root, the host commands, and names the leading candidates with the measurements that separate them. The cause is not found; a cause in the hub of `engine/fps-agent/src/transport.rs` would stop at the trace.

### Shared page notes

- **Agent log lines:** the exact diff for `engine/fps-agent/src/run.rs` is in the Shared page notes of `docs/handoff/TRN-41.md`; the coordinator applies it in the same pull request.
- **Testing page:** add `engine/fps-tcp-own/tests/steady_rate.rs` (no root: an open loop of short sessions on memory ports, flat completed rate and stack state over the second half) to the list of no root tests of the TRN workstream.
- **Module-Development:** no entry.

## [2026-11-29] ingest | TRN-41 round 2: the event of repeat 3, the thread split, the cause as far as the data shows

The guest runs at f52d1fe2 passed 4 of 4 (3 x 120 s and 600 s at 90,000 per second), so the fall of the deciding run is intermittent. Repeat 3 shows how it starts: the application side stops taking sessions (accept queue 6 to 27,402, accept waiters 8 to 0) while no lane counter moves, SYNs are dropped at the full backlog and retransmitted at the 200 ms timeout, and the goodput falls to 60 to 75% of the offered rate until the load ends. The machine is 93% busy at this rate (lanes 5.93 vCPUs, workers 1.25, hub 0.22), so a stall of a few hundred milliseconds does not drain. The own stack alone drains an accept stall at the rate of the headroom (`accept_stall_probe`, a regular test for 400 ms at 8%). The files lack the per-thread series of an event, the perf split (`perf-by-thread.txt` is empty because perf ran without root), and a fifth of the log lines. No TRN behavior changed; the AGT change (instrumentation of the hub and the log line, then the hub or the lane count) and the TRN candidates are in the handoff. The Transport page states the rate and what an open loop beyond it does.

### Shared page notes

- **Agent log lines and hub counters (AGT):** `docs/handoff/TRN-41.md`, section 5, A to C, for the vetting agent (do not edit `engine/fps-agent/` in this PR).
- **Testing page:** add `engine/fps-datapath/tests/threaded_rate.rs` (ignored probe with `RATE`, `SECS`, `LANES`, `WORKERS`, `SPIN`, `SLEEP_US`) and the ignored probes `accept_stall_probe` and `empty_pass_cost` of `engine/fps-tcp-own/tests/steady_rate.rs` next to the round 1 entry.
- **Module-Development:** no entry.
