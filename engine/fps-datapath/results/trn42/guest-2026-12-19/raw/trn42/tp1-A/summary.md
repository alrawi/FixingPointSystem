# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 31.3 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 23.82 | n/a | 10.00 | n/a | 238.2% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 23.82 to 23.82 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 23.82 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 1017087, handoff_in 1017087, handoff_dropped 0, unowned 3, rx_only_frames 580773, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 280, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 2618534, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 126896, handoff_in 68786, handoff_dropped 0, unowned 0, rx_only_frames 69057, ring_high_water 229, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 2704177, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 141019, handoff_in 132949, handoff_dropped 0, unowned 0, rx_only_frames 89800, ring_high_water 242, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 3093125, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 109508, handoff_in 140925, handoff_dropped 0, unowned 0, rx_only_frames 67481, ring_high_water 233, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3181120, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 134731, handoff_in 145831, handoff_dropped 0, unowned 0, rx_only_frames 58862, ring_high_water 280, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2855707, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 113532, handoff_in 110406, handoff_dropped 0, unowned 1, rx_only_frames 59994, ring_high_water 245, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2985294, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 127952, handoff_in 118381, handoff_dropped 0, unowned 0, rx_only_frames 75560, ring_high_water 230, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3134656, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 142368, handoff_in 117426, handoff_dropped 0, unowned 2, rx_only_frames 80165, ring_high_water 278, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 3108218, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 121081, handoff_in 182383, handoff_dropped 0, unowned 0, rx_only_frames 79854, ring_high_water 271, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 9109755, handoff_in 9109755, handoff_dropped 0, unowned 3, rx_only_frames 5081537, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 625, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5231115, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1077895, handoff_in 1159908, handoff_dropped 0, unowned 0, rx_only_frames 592197, ring_high_water 543, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5104700, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1159581, handoff_in 1093129, handoff_dropped 0, unowned 0, rx_only_frames 679235, ring_high_water 527, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5155225, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1200296, handoff_in 1095647, handoff_dropped 0, unowned 0, rx_only_frames 651067, ring_high_water 625, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5367888, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1261957, handoff_in 1152645, handoff_dropped 0, unowned 0, rx_only_frames 714929, ring_high_water 541, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5486784, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1056089, handoff_in 1181095, handoff_dropped 0, unowned 1, rx_only_frames 612476, ring_high_water 582, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5287481, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1145768, handoff_in 1144542, handoff_dropped 0, unowned 0, rx_only_frames 586173, ring_high_water 511, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5333211, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1058222, handoff_in 1149805, handoff_dropped 0, unowned 2, rx_only_frames 597321, ring_high_water 526, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5256481, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1149947, handoff_in 1132984, handoff_dropped 0, unowned 0, rx_only_frames 648139, ring_high_water 512, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 8497063, handoff_in 8497063, handoff_dropped 0, unowned 3, rx_only_frames 4744950, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 867, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5372742, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1062948, handoff_in 1071122, handoff_dropped 0, unowned 0, rx_only_frames 593513, ring_high_water 639, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5273815, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1008956, handoff_in 1026793, handoff_dropped 0, unowned 0, rx_only_frames 553684, ring_high_water 600, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5355338, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1146921, handoff_in 1047842, handoff_dropped 0, unowned 0, rx_only_frames 650949, ring_high_water 755, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5347542, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1092716, handoff_in 1107682, handoff_dropped 0, unowned 0, rx_only_frames 608028, ring_high_water 607, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5312659, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1030153, handoff_in 1079912, handoff_dropped 0, unowned 1, rx_only_frames 587287, ring_high_water 560, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5372268, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1074287, handoff_in 1069722, handoff_dropped 0, unowned 0, rx_only_frames 571491, ring_high_water 867, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5304074, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 999943, handoff_in 1078584, handoff_dropped 0, unowned 2, rx_only_frames 569819, ring_high_water 624, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5190002, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1081139, handoff_in 1015406, handoff_dropped 0, unowned 0, rx_only_frames 610179, ring_high_water 606, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 1519639 session sides of 18 KiB (budget 26712 MiB of 30821 MiB available); --memory-limit SIZE or off changes it | ceiling 1519639 session sides of 18 KiB (budget 26712 MiB of 30821 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1479 probes, least available 30677 MiB, process grew 114 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 1518053 session sides of 18 KiB (budget 26684 MiB of 30789 MiB available); --memory-limit SIZE or off changes it | ceiling 1518053 session sides of 18 KiB (budget 26684 MiB of 30789 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1462 probes, least available 30626 MiB, process grew 211 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 1518278 session sides of 18 KiB (budget 26688 MiB of 30793 MiB available); --memory-limit SIZE or off changes it | ceiling 1518278 session sides of 18 KiB (budget 26688 MiB of 30793 MiB available), peak live 512, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1485 probes, least available 30252 MiB, process grew 598 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

- No session_rate or concurrency level in this run.

## Memory for tier T1 (2,000,000 held sessions)

- No concurrency level with a guard figure, so no cost per side is measured.

## Sysctls of the client and the server namespace

- af_xdp fs.nr_open: client 2147483584 (same)
- af_xdp net.core.rmem_max: client 4194304 (same)
- af_xdp net.core.somaxconn: client 4096 (same)
- af_xdp net.core.wmem_max: client 4194304 (same)
- af_xdp net.ipv4.ip_local_port_range: client 32768 60999 (same)
- af_xdp net.ipv4.tcp_congestion_control: client cubic (same)
- af_xdp net.ipv4.tcp_max_syn_backlog: client 2048 (same)
- af_xdp net.ipv4.tcp_max_tw_buckets: client 131072 (same)
- af_xdp net.ipv4.tcp_syncookies: client 1 (same)
- af_xdp net.ipv4.tcp_tw_reuse: client 2 (same)

## Ports and bound XDP mode

- af_xdp, client port `eth1`: driver virtio_net, MTU 1500, channels combined 8 of 16
- af_xdp, server port `eth2`: driver virtio_net, MTU 1500, channels combined 8 of 16
  - agent bound port client0 on `eth1`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE
  - agent bound port server0 on `eth2`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE

## Load of the host during the runs

- af_xdp throughput 16: load 10.79, guest CPU busy 41.1%, steal 0.0%, passed True
- af_xdp throughput 64: load 11.01, guest CPU busy 84.5%, steal 0.1%, passed True
- af_xdp throughput 256: load 11.35, guest CPU busy 90.1%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
