# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 100,051 (top of ladder) | n/a | 100,000 | n/a | 100.1% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 3 | 100,051 to 100,758 | 100,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 100,758 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 100000, all lanes: handoff_out 49157038, handoff_in 49157038, handoff_dropped 0, unowned 4, rx_only_frames 28087125, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 by lane: lane 0: tcp_frames 7084780, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6135859, handoff_in 6138880, handoff_dropped 0, unowned 0, rx_only_frames 3500508, ring_high_water 80, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 7090847, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6152648, handoff_in 6145998, handoff_dropped 0, unowned 2, rx_only_frames 3515886, ring_high_water 87, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 7090971, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6150389, handoff_in 6141503, handoff_dropped 0, unowned 0, rx_only_frames 3510606, ring_high_water 76, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 7092803, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6147118, handoff_in 6153790, handoff_dropped 0, unowned 0, rx_only_frames 3511261, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 7092069, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6126699, handoff_in 6145984, handoff_dropped 0, unowned 0, rx_only_frames 3496555, ring_high_water 78, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 7092089, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6141852, handoff_in 6145448, handoff_dropped 0, unowned 0, rx_only_frames 3515691, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 7092377, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6148202, handoff_in 6145746, handoff_dropped 0, unowned 0, rx_only_frames 3515060, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 7089006, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6154271, handoff_in 6139689, handoff_dropped 0, unowned 2, rx_only_frames 3521558, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 100000, all lanes: handoff_out 49077044, handoff_in 49077044, handoff_dropped 0, unowned 4, rx_only_frames 28039233, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 by lane: lane 0: tcp_frames 7060630, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6124844, handoff_in 6120458, handoff_dropped 0, unowned 0, rx_only_frames 3493283, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 7070656, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6143744, handoff_in 6131438, handoff_dropped 0, unowned 2, rx_only_frames 3509928, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 7082932, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6138741, handoff_in 6136810, handoff_dropped 0, unowned 0, rx_only_frames 3504360, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 7086478, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6137714, handoff_in 6149099, handoff_dropped 0, unowned 0, rx_only_frames 3506128, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 7085772, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6115241, handoff_in 6142873, handoff_dropped 0, unowned 0, rx_only_frames 3490561, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 7076735, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6133102, handoff_in 6134384, handoff_dropped 0, unowned 0, rx_only_frames 3510101, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 7080980, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6137346, handoff_in 6136656, handoff_dropped 0, unowned 0, rx_only_frames 3508828, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 7070520, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6146312, handoff_in 6125326, handoff_dropped 0, unowned 2, rx_only_frames 3516044, ring_high_water 83, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 100000, all lanes: handoff_out 49121415, handoff_in 49121415, handoff_dropped 0, unowned 4, rx_only_frames 28068639, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 by lane: lane 0: tcp_frames 7075783, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6129237, handoff_in 6132938, handoff_dropped 0, unowned 0, rx_only_frames 3497208, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 7082767, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6148796, handoff_in 6140415, handoff_dropped 0, unowned 2, rx_only_frames 3513729, ring_high_water 103, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 7085632, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6145040, handoff_in 6139069, handoff_dropped 0, unowned 0, rx_only_frames 3508075, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 7083589, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6145343, handoff_in 6145272, handoff_dropped 0, unowned 0, rx_only_frames 3510215, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 7089428, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6121358, handoff_in 6146072, handoff_dropped 0, unowned 0, rx_only_frames 3493772, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 7086785, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6136784, handoff_in 6142825, handoff_dropped 0, unowned 0, rx_only_frames 3513394, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 7086637, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6144006, handoff_in 6141102, handoff_dropped 0, unowned 0, rx_only_frames 3513071, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 7080405, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6150851, handoff_in 6133722, handoff_dropped 0, unowned 2, rx_only_frames 3519175, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 100000: both: ceiling 725303 session sides of 18 KiB (budget 12749 MiB of 14863 MiB available); --memory-limit SIZE or off changes it | ceiling 725303 session sides of 18 KiB (budget 12749 MiB of 14863 MiB available), peak live 658, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6357 probes, least available 14785 MiB, process grew 101 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 100000 repeat 2: both: ceiling 725227 session sides of 18 KiB (budget 12748 MiB of 14861 MiB available); --memory-limit SIZE or off changes it | ceiling 725227 session sides of 18 KiB (budget 12748 MiB of 14861 MiB available), peak live 1006, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6363 probes, least available 14777 MiB, process grew 105 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 100000 repeat 3: both: ceiling 725192 session sides of 18 KiB (budget 12747 MiB of 14861 MiB available); --memory-limit SIZE or off changes it | ceiling 725192 session sides of 18 KiB (budget 12747 MiB of 14861 MiB available), peak live 1265, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6360 probes, least available 14763 MiB, process grew 115 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 100000 | 658 | 14,863 | 14,785 | 121.4 | 0 | no |
| af_xdp | session_rate 100000 repeat 2 | 1,006 | 14,861 | 14,777 | 85.5 | 0 | no |
| af_xdp | session_rate 100000 repeat 3 | 1,265 | 14,861 | 14,763 | 79.3 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- No concurrency level with a guard figure, so no cost per side is measured.

## Sysctls of the client and the server namespace

- af_xdp fs.nr_open: client 2147483584 (same)
- af_xdp net.core.rmem_max: client 4194304 (same)
- af_xdp net.core.somaxconn: client 4096 (same)
- af_xdp net.core.wmem_max: client 4194304 (same)
- af_xdp net.ipv4.ip_local_port_range: client 32768 60999 (same)
- af_xdp net.ipv4.tcp_congestion_control: client cubic (same)
- af_xdp net.ipv4.tcp_max_syn_backlog: client 1024 (same)
- af_xdp net.ipv4.tcp_max_tw_buckets: client 65536 (same)
- af_xdp net.ipv4.tcp_syncookies: client 1 (same)
- af_xdp net.ipv4.tcp_tw_reuse: client 2 (same)

## Ports and bound XDP mode

- af_xdp, client port `eth1`: driver virtio_net, MTU 1500, channels combined 8 of 16
- af_xdp, server port `eth2`: driver virtio_net, MTU 1500, channels combined 8 of 16
  - agent bound port client0 on `eth1`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE
  - agent bound port server0 on `eth2`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE

## Load of the host during the runs

- af_xdp session_rate 100000: load 13.83, guest CPU busy 92.8%, steal 0.0%, passed True
- af_xdp session_rate 100000 repeat 2: load 13.4, guest CPU busy 92.8%, steal 0.0%, passed True
- af_xdp session_rate 100000 repeat 3: load 13.56, guest CPU busy 92.7%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
