# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | 440,000 (top of ladder) | n/a | 2,000,000 | n/a | 22.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 440,000 to 440,000 | 440,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 440,000 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 440000, all lanes: handoff_out 4949167, handoff_in 4949167, handoff_dropped 0, unowned 238, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 187, drop_owner_age_max_us 0
  - concurrency 440000 by lane: lane 0: tcp_frames 329918, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 308859, handoff_in 309274, handoff_dropped 0, unowned 76, rx_only_frames 0, ring_high_water 90, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 329867, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 308745, handoff_in 309291, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 107, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 329967, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309087, handoff_in 309422, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 143, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 329871, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 308977, handoff_in 309251, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 96, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 329883, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309077, handoff_in 309216, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 66, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 329924, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309278, handoff_in 309357, handoff_dropped 0, unowned 22, rx_only_frames 0, ring_high_water 158, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 329926, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309272, handoff_in 309301, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 128, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 329933, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309171, handoff_in 309323, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 100, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 329979, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309301, handoff_in 309304, handoff_dropped 0, unowned 22, rx_only_frames 0, ring_high_water 158, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 329894, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309362, handoff_in 309276, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 149, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 329845, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309582, handoff_in 309305, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 116, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 329931, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309406, handoff_in 309316, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 147, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 329861, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309949, handoff_in 309316, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 146, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 329958, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309623, handoff_in 309200, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 106, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 329881, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309692, handoff_in 309241, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 177, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 330352, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 309786, handoff_in 309774, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 187, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 440000: both: ceiling 6227138 session sides of 18 KiB (budget 109461 MiB of 125391 MiB available); --memory-limit SIZE or off changes it | ceiling 6227138 session sides of 18 KiB (budget 109461 MiB of 125391 MiB available), peak live 880000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1602 probes, least available 113252 MiB, process grew 13153 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 440000 | 880,000 | 125,391 | 113,252 | 14.1 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 14.1 KiB per side (concurrency 440000, 880,000 live sides) they hold 54 GiB, and the guard at its default needs about 62 GiB available to admit them (budget 7/8 of available less 256 MiB).

## Sysctls of the client and the server namespace

- af_xdp fs.file-max: client 9223372036854775807 (same)
- af_xdp fs.nr_open: client 2147483584 (same)
- af_xdp net.core.rmem_max: client 4194304 (same)
- af_xdp net.core.somaxconn: client 4096 (same)
- af_xdp net.core.wmem_max: client 4194304 (same)
- af_xdp net.ipv4.ip_local_port_range: client 32768 60999 (same)
- af_xdp net.ipv4.tcp_congestion_control: client cubic (same)
- af_xdp net.ipv4.tcp_max_syn_backlog: client 4096 (same)
- af_xdp net.ipv4.tcp_max_tw_buckets: client 262144 (same)
- af_xdp net.ipv4.tcp_syncookies: client 1 (same)
- af_xdp net.ipv4.tcp_tw_reuse: client 2 (same)

## Ports and bound XDP mode

- af_xdp, client port `enp8s0np0`: driver ice, MTU 1500, channels combined 16 of 16
- af_xdp, server port `enp9s0np1`: driver ice, MTU 1500, channels combined 16 of 16
  - agent bound port client0 on `enp8s0np0`: attach native, queues 16 (16 zero copy), xdp_driver_mode XDP_MODE_ZERO_COPY
  - agent bound port server0 on `enp9s0np1`: attach native, queues 16 (16 zero copy), xdp_driver_mode XDP_MODE_ZERO_COPY

## Load of the host during the runs

- af_xdp concurrency 440000: load 10.72, guest CPU busy 30.1%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
