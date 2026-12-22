# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | 1,000,000 (top of ladder) | n/a | 2,000,000 | n/a | 50.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 1,000,000 to 1,000,000 | 1,000,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 1,000,000 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 1e+06, all lanes: handoff_out 12566517, handoff_in 12566517, handoff_dropped 124180, unowned 234, rx_only_frames 0, dropped_owner_idle 116843, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 48533
  - concurrency 1e+06 by lane: lane 0: tcp_frames 827668, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 789052, handoff_in 775527, handoff_dropped 8601, unowned 70, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 7806, drop_owner_age_max_us 46902, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 862506, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 787497, handoff_in 808884, handoff_dropped 6030, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 5772, drop_owner_age_max_us 46524, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 823014, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 786325, handoff_in 771279, handoff_dropped 10599, unowned 25, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 10188, drop_owner_age_max_us 41645, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 856912, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 787434, handoff_in 803542, handoff_dropped 6660, unowned 2, rx_only_frames 0, ring_high_water 3847, dropped_owner_idle 6382, drop_owner_age_max_us 46922, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 810201, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 789667, handoff_in 759499, handoff_dropped 10584, unowned 4, rx_only_frames 0, ring_high_water 2801, dropped_owner_idle 9818, drop_owner_age_max_us 46876, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 849289, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 787280, handoff_in 796818, handoff_dropped 7933, unowned 8, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 7453, drop_owner_age_max_us 45749, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 831973, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 789637, handoff_in 779701, handoff_dropped 10761, unowned 10, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 9577, drop_owner_age_max_us 46359, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 801138, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 791403, handoff_in 750876, handoff_dropped 9204, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 8537, drop_owner_age_max_us 42127, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 846135, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 783603, handoff_in 793741, handoff_dropped 7274, unowned 33, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 6848, drop_owner_age_max_us 48533, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 819009, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 782158, handoff_in 767566, handoff_dropped 5516, unowned 8, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 5310, drop_owner_age_max_us 38225, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 847736, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 780538, handoff_in 795181, handoff_dropped 3747, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 3279, drop_owner_age_max_us 40912, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 829466, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 782795, handoff_in 777655, handoff_dropped 7628, unowned 18, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 7622, drop_owner_age_max_us 38864, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 848000, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 780562, handoff_in 796186, handoff_dropped 5112, unowned 0, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 4412, drop_owner_age_max_us 35154, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 853557, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 785066, handoff_in 800252, handoff_dropped 8387, unowned 16, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 8100, drop_owner_age_max_us 41836, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 858994, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 778972, handoff_in 806111, handoff_dropped 3384, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 3384, drop_owner_age_max_us 32662, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 835652, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 784528, handoff_in 783699, handoff_dropped 12760, unowned 8, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 12355, drop_owner_age_max_us 42176, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 1e+06: both: ceiling 6218963 session sides of 18 KiB (budget 109317 MiB of 125227 MiB available); --memory-limit SIZE or off changes it | ceiling 6218963 session sides of 18 KiB (budget 109317 MiB of 125227 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2235 probes, least available 95735 MiB, process grew 30573 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 1e+06 | 2,000,000 | 125,227 | 95,735 | 15.1 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 15.1 KiB per side (concurrency 1e+06, 2,000,000 live sides) they hold 58 GiB, and the guard at its default needs about 66 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 1e+06: load 13.5, guest CPU busy 36.3%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
