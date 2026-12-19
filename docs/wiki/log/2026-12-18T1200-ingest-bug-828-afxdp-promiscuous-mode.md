## [2026-12-18] ingest | Bug #828: an AF_XDP port holds promiscuous mode while it is open

On an Intel E810 (`ice`) every session failed because the NIC's unicast filter dropped frames for the synthetic host MACs of the agent (95,897 failed, 0 succeeded); with `promisc on` the same run passed (22,103 sessions). `fps_backend_afxdp::open_port` now takes a reference on the kernel's promiscuous mode for as long as the port is open: an `AF_PACKET`/`SOCK_RAW` socket with protocol 0 and `PACKET_ADD_MEMBERSHIP` with `PACKET_MR_PROMISC`, held by every queue next to the XDP link. The kernel releases it when the last queue drops, also on a crash or kill, and never clears a mode that someone else set. `PortConfig::promiscuous` (default true) turns it off, `PortInfo::promiscuous` reports it, a refusal is `AfXdpError::Syscall` with the step `set promiscuous mode`, and the agent's port line ends with `promiscuous yes`. Tests: `tests/promisc_veth.rs` (flag set after open, kept while one queue lives, clear after the last drops, clear with `promiscuous: false`, a foreign mode survives) and a config default unit test. Out of scope, for the owner: ice Safe Mode (no DDP package, 1 queue, generic XDP although detection says native) could be detected and reported.

### Shared page notes

- **Testing page:** add `engine/fps-backend-afxdp/tests/promisc_veth.rs` (root or `sudo -n`, veth pair, reads `IFF_PROMISC` from sysfs; skips like `rxqueues_veth.rs`).
- **Module-Development:** no entry.
