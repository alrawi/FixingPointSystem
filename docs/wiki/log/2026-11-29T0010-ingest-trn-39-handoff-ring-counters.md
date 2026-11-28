## [2026-11-29] ingest | TRN-39 one handoff ring per lane, and the ring and socket counters

Evidence (guest fps-qa06, qa06 throughput, AF_XDP, cfb2066a, measured by the coordinator): at 64 flows every lane dropped 1,249 to 2,713 frames against about 750,000 handoffs with the ring at 256 of 256, 10 to 30% of the drops while the owner had been away from its receive pass for 1 to 4 ms; at 16 flows lanes 5 to 7 dropped while lanes 0 to 4 had room; the kernel socket counters were 0 everywhere. Remedy: one ring of 4,096 frames per lane and arm for all producers (115 MB at 8 lanes, 230 MB at 16). The Transport page states the burst and what happens beyond it. The guest acceptance runs are still to come.

### Shared page notes

- **Agent lane log line (engine/fps-agent/src/run.rs, outside TRN):** done in this PR as its own commit. The lane line ends with `ring_high_water`, `dropped_owner_idle`, `drop_owner_age_max_us`, `kernel_rx_dropped`, `kernel_rx_ring_full`, `kernel_rx_fill_empty`. The coordinator may keep or replace it.
- **Testing page:** add `engine/fps-datapath/tests/handoff_bulk.rs` (TRN-39, no root): four lanes, eight queues per side, lane 0 sleeps 5 ms every 25 ms during 2 MiB uploads, every byte checked, `handoff_dropped` 0; with a ring of 16 frames the drops are counted.
- **Module-Development:** no entry.
