## [2026-11-29] ingest | TRN-41 round 1: the timeline of the 120 s run, the counters, the test without root

Issue #774. Round 1 reads the committed files of the QA-06 run of 2026-11-29 and finds that the AF_XDP rate at 90,000 per second falls at the ninth second of the steady phase (snapshot 11, 07:21:45, 64% completed), with the accepted sessions of the server side and the live sessions as the first counters to move, that it recovers by itself after 47 s and falls again 18 s later, and that the last 45 s end with every accept refused by the memory guard while only about 1,800 sessions are live. The own stack alone does not reproduce the fall on memory ports (flat state for 130 s at the rate of a lane, 59 port counter wraps with no conflict, a 1 s stall recovers). The package adds the counters that the timeline lacks to `HostCounters`, `OwnStats`, `LaneStats` and `Monitor`, a test without root, the host commands, and names the leading candidates with the measurements that separate them. The cause is not found; a cause in the hub of `engine/fps-agent/src/transport.rs` would stop at the trace.

### Shared page notes

- **Agent log lines:** the exact diff for `engine/fps-agent/src/run.rs` is in the Shared page notes of `docs/handoff/TRN-41.md`; the coordinator applies it in the same pull request.
- **Testing page:** add `engine/fps-tcp-own/tests/steady_rate.rs` (no root: an open loop of short sessions on memory ports, flat completed rate and stack state over the second half) to the list of no root tests of the TRN workstream.
- **Module-Development:** no entry.
