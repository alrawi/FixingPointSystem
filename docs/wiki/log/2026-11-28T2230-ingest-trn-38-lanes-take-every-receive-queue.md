## [2026-11-28] ingest | TRN-38 lanes take the frames of every receive queue (bug 746)

TRN-38 implements the remedy that the vetting agent chose for bug #746.

- `open_port` counts the receive queues after the XDP program attaches and binds every one (`OpenedPort::rx_only`, queue counts in `PortInfo`). More than 64 receive queues are refused with an error that names `ethtool -L`.
- `fps-datapath` has a steering layer under the splitter of each arm (`steer.rs`): an owner per frame (destination MAC, ARP or neighbor solicitation target, DHCP client), and one bounded atomic ring per ordered pair of lanes. `Datapath::start_on_queues` and `RxOnly` are additive, `Datapath::start` is unchanged, and `engine/fps-agent` builds unchanged. `DatapathConfig::handoff` (on) and `handoff_ring` (256) are new fields that `..DatapathConfig::default()` callers do not notice.
- `LaneStats` gained `handoff_client` and `handoff_server`.
- `fps_backend_afxdp::memory::spread_pair` reproduces bug 746 without KVM.
- Decision taken in the package: a frame that no lane owns is counted in `unowned` and given to the splitter of the lane that took it, which drops it as before. The catalog says "dropped as today", and this keeps the router advertisements and the other multicast frames that the ND hook gets today.

### Shared page notes

- Workflows: no change is needed. The `afxdp` job of `trn.yml` runs `cargo test -p fps-backend-afxdp` with `FPS_REQUIRE_AFXDP=1`, which now includes `tests/rxqueues_veth.rs`. The bridge test uses `ip` and `tc` (`iproute2`, in the runner image). If `tc` cannot load `act_skbedit`, the test lets the bridge choose the queues and still proves from the counters that frames arrived on foreign and receive only queues.
- Module-Development "Watch out for": nothing. TRN-38 changes no module interface.
- Testing page: add `engine/fps-datapath/tests/handoff.rs` (no root) and `engine/fps-backend-afxdp/tests/rxqueues_veth.rs` (root, `afxdp` job) to the list of transport tests.
