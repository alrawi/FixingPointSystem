## [2026-12-22] ingest | bug #872: two tests that failed on a slow runner compare what can be compared

Two tests failed one after the other in the job `rust` of a pull request that changes no engine code. Neither shows a fault of the engine.

- `the_lines_end_with_the_sessions_handed_over_and_the_offers_at_a_full_queue` (fps-agent, `stack_second`) asked that `accept_handed` is not below `hub_routed` in the last stack second line. The line takes the lane figures first and the routed total after them, while sessions still arrive. The test now compares the routed total of each line with the lane figures of the next line.
- `a_server_worker_taps_the_sessions_it_accepts` (fps-runtime, `capture`) asked that the timestamps of a whole capture file do not go back. The writer appends a session when it ends, so the packets of two sessions that overlap are not in time order in the file, and the readers sort them (Capture page). On a slow runner sessions overlap. The shared helper now asks it of each session.

No code outside the tests changed. The causes are read from the code and from the two failure messages. Neither failure came again in 12 runs of each old test on a machine of two cores with six busy loops, so the change is not shown to end them; the new tests pass there 12 of 12.
