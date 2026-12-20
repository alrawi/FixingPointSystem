## [2026-12-20] ingest | bug-840 AF_XDP at 16 vCPU: the single hub thread saturates

The AF_XDP concurrency failure at 484,000 (16 vCPU, 16 lanes) is the one hub thread at 1.00 busy: the 1,024 deep call queue fills, the hub resets completed sessions (client failed sessions equal `hub_reset_queue_full`, 232,142), then the 4,096 deep lane backlogs fill and SYNs drop. The backlog is per lane and not divided by the lane count. A session costs 1.9 to 2.1 times the CPU at 16 vCPU (94 us against 47 us on the ramp), so the hub has less room; its ceiling is about 205,000 to 225,000 accepted sessions per second (same mechanism as #815). Analysis and proposal in `docs/handoff/bug-840.md`; no code change, the coordinator plans the design change (hub per lane or direct routing, back pressure instead of a reset, a host test with `--lanes 8` on 16 vCPU first).

### Shared page notes

none
