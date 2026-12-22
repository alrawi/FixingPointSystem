# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | 600,000 (top of ladder) | n/a | 2,000,000 | n/a | 30.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 600,000 to 600,000 | 600,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 600,000 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 600000, all lanes: handoff_out 7196281, handoff_in 7196281, handoff_dropped 36169, unowned 220, rx_only_frames 0, dropped_owner_idle 33263, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 32365
  - concurrency 600000 by lane: lane 0: tcp_frames 498897, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 449126, handoff_in 467615, handoff_dropped 2351, unowned 72, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2332, drop_owner_age_max_us 29923, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 483082, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 449888, handoff_in 452842, handoff_dropped 2455, unowned 0, rx_only_frames 0, ring_high_water 3146, dropped_owner_idle 2358, drop_owner_age_max_us 32365, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 472215, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 451404, handoff_in 442585, handoff_dropped 2489, unowned 6, rx_only_frames 0, ring_high_water 2292, dropped_owner_idle 2336, drop_owner_age_max_us 30492, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 470794, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 450766, handoff_in 440884, handoff_dropped 2906, unowned 10, rx_only_frames 0, ring_high_water 3422, dropped_owner_idle 2843, drop_owner_age_max_us 32358, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 480178, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 450529, handoff_in 449989, handoff_dropped 2166, unowned 6, rx_only_frames 0, ring_high_water 3245, dropped_owner_idle 1883, drop_owner_age_max_us 32354, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 499043, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 449983, handoff_in 467670, handoff_dropped 2638, unowned 13, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2388, drop_owner_age_max_us 32323, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 479278, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 450426, handoff_in 449249, handoff_dropped 3211, unowned 12, rx_only_frames 0, ring_high_water 3074, dropped_owner_idle 3021, drop_owner_age_max_us 32346, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 465500, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 451662, handoff_in 436046, handoff_dropped 2360, unowned 22, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2253, drop_owner_age_max_us 32357, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 489812, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 449848, handoff_in 459036, handoff_dropped 2085, unowned 15, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2085, drop_owner_age_max_us 32153, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 477074, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 448669, handoff_in 446576, handoff_dropped 2987, unowned 20, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2987, drop_owner_age_max_us 30859, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 471849, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 450161, handoff_in 442314, handoff_dropped 2824, unowned 6, rx_only_frames 0, ring_high_water 4030, dropped_owner_idle 2534, drop_owner_age_max_us 29436, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 478049, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 448341, handoff_in 447671, handoff_dropped 875, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 873, drop_owner_age_max_us 26981, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 470120, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 450144, handoff_in 440335, handoff_dropped 2327, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 1382, drop_owner_age_max_us 32334, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 484248, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 448597, handoff_in 453220, handoff_dropped 849, unowned 8, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 370, drop_owner_age_max_us 20870, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 485752, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 447514, handoff_in 455616, handoff_dropped 1268, unowned 8, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 1245, drop_owner_age_max_us 30351, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 474119, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 449223, handoff_in 444633, handoff_dropped 2378, unowned 10, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2373, drop_owner_age_max_us 30703, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 600000: both: ceiling 6223773 session sides of 18 KiB (budget 109402 MiB of 125323 MiB available); --memory-limit SIZE or off changes it | ceiling 6223773 session sides of 18 KiB (budget 109402 MiB of 125323 MiB available), peak live 1200000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1831 probes, least available 108069 MiB, process grew 18339 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 600000 | 1,200,000 | 125,323 | 108,069 | 14.7 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 14.7 KiB per side (concurrency 600000, 1,200,000 live sides) they hold 56 GiB, and the guard at its default needs about 64 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 600000: load 10.03, guest CPU busy 27.1%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
