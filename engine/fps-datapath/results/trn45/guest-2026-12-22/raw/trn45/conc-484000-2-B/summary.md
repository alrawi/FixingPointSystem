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

- concurrency 484000, all lanes: handoff_out 5559419, handoff_in 5559419, handoff_dropped 1954, unowned 216, rx_only_frames 0, dropped_owner_idle 1742, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 13142
  - concurrency 484000 by lane: lane 0: tcp_frames 371691, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347123, handoff_in 348423, handoff_dropped 95, unowned 70, rx_only_frames 0, ring_high_water 1746, dropped_owner_idle 95, drop_owner_age_max_us 11083, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 365943, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347491, handoff_in 343071, handoff_dropped 69, unowned 14, rx_only_frames 0, ring_high_water 1010, dropped_owner_idle 69, drop_owner_age_max_us 11140, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 367569, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347611, handoff_in 344620, handoff_dropped 210, unowned 6, rx_only_frames 0, ring_high_water 2297, dropped_owner_idle 44, drop_owner_age_max_us 11127, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 372445, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347119, handoff_in 349177, handoff_dropped 105, unowned 0, rx_only_frames 0, ring_high_water 3950, dropped_owner_idle 103, drop_owner_age_max_us 11249, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 373887, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346932, handoff_in 350400, handoff_dropped 129, unowned 6, rx_only_frames 0, ring_high_water 3654, dropped_owner_idle 129, drop_owner_age_max_us 11082, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 367519, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347623, handoff_in 344603, handoff_dropped 111, unowned 7, rx_only_frames 0, ring_high_water 2927, dropped_owner_idle 111, drop_owner_age_max_us 11145, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 367748, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347510, handoff_in 344719, handoff_dropped 60, unowned 8, rx_only_frames 0, ring_high_water 3666, dropped_owner_idle 60, drop_owner_age_max_us 11168, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 369862, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347330, handoff_in 346711, handoff_dropped 24, unowned 20, rx_only_frames 0, ring_high_water 2197, dropped_owner_idle 24, drop_owner_age_max_us 11069, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 369070, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347532, handoff_in 345904, handoff_dropped 0, unowned 15, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 375341, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347208, handoff_in 351852, handoff_dropped 67, unowned 8, rx_only_frames 0, ring_high_water 3205, dropped_owner_idle 67, drop_owner_age_max_us 11152, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 369987, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347867, handoff_in 346920, handoff_dropped 402, unowned 12, rx_only_frames 0, ring_high_water 2671, dropped_owner_idle 358, drop_owner_age_max_us 12810, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 367771, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347816, handoff_in 344747, handoff_dropped 84, unowned 18, rx_only_frames 0, ring_high_water 1748, dropped_owner_idle 84, drop_owner_age_max_us 11084, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 373853, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347594, handoff_in 350535, handoff_dropped 38, unowned 2, rx_only_frames 0, ring_high_water 2728, dropped_owner_idle 38, drop_owner_age_max_us 11149, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 368223, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347748, handoff_in 345092, handoff_dropped 56, unowned 20, rx_only_frames 0, ring_high_water 1736, dropped_owner_idle 56, drop_owner_age_max_us 11948, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 373472, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347536, handoff_in 350244, handoff_dropped 423, unowned 2, rx_only_frames 0, ring_high_water 3282, dropped_owner_idle 423, drop_owner_age_max_us 13142, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 375870, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347379, handoff_in 352401, handoff_dropped 81, unowned 8, rx_only_frames 0, ring_high_water 3018, dropped_owner_idle 81, drop_owner_age_max_us 11071, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 484000: both: ceiling 6218102 session sides of 18 KiB (budget 109302 MiB of 125209 MiB available); --memory-limit SIZE or off changes it | ceiling 6218102 session sides of 18 KiB (budget 109302 MiB of 125209 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1662 probes, least available 111754 MiB, process grew 14620 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 484000 | 968,000 | 125,209 | 111,754 | 14.2 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 14.2 KiB per side (concurrency 484000, 968,000 live sides) they hold 54 GiB, and the guard at its default needs about 62 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 484000: load 12.94, guest CPU busy 29.3%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
