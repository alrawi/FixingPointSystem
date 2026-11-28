## [2026-11-29] ingest | TRN-39 instrumentation of the handoff rings and socket counters

Work in progress. The instrumentation is in; the remedy waits for the guest measurement (see docs/handoff/TRN-39.md, Host test).

### Shared page notes

- **Agent lane log line (engine/fps-agent/src/run.rs, near line 915, outside TRN):** add the new fields of `HandoffCounters` for both arms of each lane: `drop_owner_age_max_us`, `dropped_owner_idle`, the maximum of `ring_high_water`, and the sum over `kernel` of `rx_dropped`, `rx_ring_full`, `rx_fill_ring_empty_descs`. Done in this PR as its own commit (the lane line of `run.rs` now ends with `ring_high_water`, `dropped_owner_idle`, `drop_owner_age_max_us`, `kernel_rx_dropped`, `kernel_rx_ring_full`, `kernel_rx_fill_empty`); the coordinator may keep or replace it.
