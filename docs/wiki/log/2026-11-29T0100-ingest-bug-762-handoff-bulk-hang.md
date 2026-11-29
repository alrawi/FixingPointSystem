## [2026-11-29] ingest | #762 handoff_bulk a_stall_beyond_the_burst_is_counted hangs

The test hung in about 9 to 13% of runs on 2 CPUs. At the hang every lane's frame counters are frozen and 1 to 3 sessions stay open: the stack (`fps-tcp-own`) has no persist timer, so when the one window update ACK of a receiver is dropped at the ring of 16 frames, a sender with a zero window and nothing in flight never probes. Fix in this PR: every case has a 20 s hard deadline that prints the lane counters, and the beyond case runs for a fixed 4 s and asserts on counters and bytes instead of completion. 200 of 200 runs pass with and without `taskset -c 0,1`.

### Shared page notes

- **Stack bug for the stack workstream:** add a persist timer to `engine/fps-tcp-own/src/host.rs` (arm a timer when data waits for a zero window with nothing in flight, probe with one segment, back off). A prototype took the loop to 60 of 60; the patch is in the report of #762.
- **Testing page:** every handoff_bulk case has a hard deadline; run a flaky test 200 times under `taskset -c 0,1` before calling it stable.
- **Module-Development:** no entry.
