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

- concurrency 600000, all lanes: handoff_out 7266381, handoff_in 7266381, handoff_dropped 44841, unowned 217, rx_only_frames 0, dropped_owner_idle 43356, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 36651
  - concurrency 600000 by lane: lane 0: tcp_frames 483871, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 455715, handoff_in 453494, handoff_dropped 1535, unowned 66, rx_only_frames 0, ring_high_water 3722, dropped_owner_idle 1504, drop_owner_age_max_us 28132, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 501012, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 454155, handoff_in 469795, handoff_dropped 3547, unowned 0, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 3547, drop_owner_age_max_us 34005, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 471399, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 455850, handoff_in 441792, handoff_dropped 4125, unowned 0, rx_only_frames 0, ring_high_water 3121, dropped_owner_idle 4124, drop_owner_age_max_us 32516, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 471970, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 455894, handoff_in 442395, handoff_dropped 1801, unowned 0, rx_only_frames 0, ring_high_water 3769, dropped_owner_idle 1690, drop_owner_age_max_us 36422, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 481994, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 455093, handoff_in 451652, handoff_dropped 2287, unowned 16, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2269, drop_owner_age_max_us 34658, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 498112, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 454534, handoff_in 467141, handoff_dropped 2052, unowned 20, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 1864, drop_owner_age_max_us 33933, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 481090, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 455598, handoff_in 450622, handoff_dropped 3104, unowned 8, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2949, drop_owner_age_max_us 32800, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 497240, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 454861, handoff_in 465966, handoff_dropped 3010, unowned 18, rx_only_frames 0, ring_high_water 4075, dropped_owner_idle 3010, drop_owner_age_max_us 31475, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 481143, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 451354, handoff_in 450517, handoff_dropped 1563, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 1368, drop_owner_age_max_us 29931, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 483065, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 453505, handoff_in 452492, handoff_dropped 1592, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 1583, drop_owner_age_max_us 31597, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 474034, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 455335, handoff_in 444334, handoff_dropped 4758, unowned 6, rx_only_frames 0, ring_high_water 2875, dropped_owner_idle 4350, drop_owner_age_max_us 32393, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 489150, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 451568, handoff_in 458637, handoff_dropped 3486, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 3482, drop_owner_age_max_us 29839, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 483923, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 454440, handoff_in 453546, handoff_dropped 4482, unowned 4, rx_only_frames 0, ring_high_water 4005, dropped_owner_idle 4377, drop_owner_age_max_us 33552, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 476237, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 452974, handoff_in 445828, handoff_dropped 2317, unowned 7, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2312, drop_owner_age_max_us 31328, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 496915, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 451219, handoff_in 465959, handoff_dropped 1597, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 1475, drop_owner_age_max_us 30604, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 482377, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 454286, handoff_in 452211, handoff_dropped 3585, unowned 16, rx_only_frames 0, ring_high_water 3273, dropped_owner_idle 3452, drop_owner_age_max_us 36651, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 600000: both: ceiling 6221983 session sides of 18 KiB (budget 109370 MiB of 125287 MiB available); --memory-limit SIZE or off changes it | ceiling 6221983 session sides of 18 KiB (budget 109370 MiB of 125287 MiB available), peak live 1200000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1884 probes, least available 108050 MiB, process grew 18356 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 600000 | 1,200,000 | 125,287 | 108,050 | 14.7 | 0 | no |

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

- af_xdp concurrency 600000: load 9.59, guest CPU busy 26.1%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
