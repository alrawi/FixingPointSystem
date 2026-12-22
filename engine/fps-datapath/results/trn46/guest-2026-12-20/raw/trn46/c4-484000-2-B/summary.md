# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | 484,000 (top of ladder) | n/a | 2,000,000 | n/a | 24.2% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 484,000 to 484,000 | 484,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 484,000 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 484000, all lanes: handoff_out 5481761, handoff_in 5481761, handoff_dropped 0, unowned 193, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 2375, drop_owner_age_max_us 0
  - concurrency 484000 by lane: lane 0: tcp_frames 364010, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342500, handoff_in 341214, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 390, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 363037, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342470, handoff_in 340358, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 258, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 369746, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342217, handoff_in 346657, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 559, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 363768, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342510, handoff_in 341036, handoff_dropped 0, unowned 48, rx_only_frames 0, ring_high_water 695, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 362989, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342542, handoff_in 340184, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 455, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 363404, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342766, handoff_in 340745, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 304, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 363161, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342580, handoff_in 340431, handoff_dropped 0, unowned 20, rx_only_frames 0, ring_high_water 251, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 363528, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342465, handoff_in 340775, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 789, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 364469, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342729, handoff_in 341665, handoff_dropped 0, unowned 9, rx_only_frames 0, ring_high_water 1641, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 363783, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342724, handoff_in 341012, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 2178, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 365904, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342937, handoff_in 343094, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 1477, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 378247, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341930, handoff_in 354563, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 1508, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 364768, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342938, handoff_in 342015, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 1283, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 365455, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342724, handoff_in 342513, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 1659, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 363843, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 343010, handoff_in 341208, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 1556, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 367225, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 342719, handoff_in 344291, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 2375, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 484000: both: ceiling 6240140 session sides of 18 KiB (budget 109689 MiB of 125652 MiB available); --memory-limit SIZE or off changes it | ceiling 6240140 session sides of 18 KiB (budget 109689 MiB of 125652 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1639 probes, least available 111856 MiB, process grew 14544 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 484000 | 968,000 | 125,652 | 111,856 | 14.6 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 14.6 KiB per side (concurrency 484000, 968,000 live sides) they hold 56 GiB, and the guard at its default needs about 64 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 484000: load 9.76, guest CPU busy 27.8%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
