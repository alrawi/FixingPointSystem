## [2026-11-28] ingest | AGT-31 the agent opens every receive queue of its ports (bug 746)

AGT-31 moves the agent onto the ports and the steering of TRN-38, the second half of the remedy for bug #746.

- `start_af_xdp` keeps the lane limit (the smaller queue count of the two ports) and the lanes that follow the workers. It takes the receive only sockets that `open_port` returns (`OpenedPort::rx_only`) and starts the datapath through `Datapath::start_on_queues` with `RxOnly`. `backend::start_on_queues_with` is the same for in memory queues, and `start_on_queues` is unchanged.
- The port line of the agent log appends `lane_queues` and `rx_only Q:mode,...` after `xdp_driver_mode`; the lane line appends the handoff counters as `key value` pairs. `bench/qa06` reads both without a change. No contract field changes.
- Tests: an in memory run on `spread_pair` ports (four lanes, eight receive queues) and a root veth test on the TRN-38 bridge layout (`tests/afxdp_veth.rs`).
- The guest acceptance (`bench/qa06/run.sh`, session_rate 1,000/s, AF_XDP forced, 8 workers and 1 worker) is the coordinator's host test, see `docs/handoff/AGT-31.md`. Bug #746 closes after it passes.

### Shared page notes

- Workflows: no change. The new veth test is in `fps-agent`'s `afxdp_veth.rs`, which the existing AF_XDP job already runs as root with `FPS_REQUIRE_AFXDP=1`; it needs `ip` and optionally `tc`.
- Module-Development "Watch out for": nothing. No module interface changes.
- Testing page: add the bridged test in `engine/fps-agent/tests/afxdp_veth.rs` to the list of AF_XDP tests.
