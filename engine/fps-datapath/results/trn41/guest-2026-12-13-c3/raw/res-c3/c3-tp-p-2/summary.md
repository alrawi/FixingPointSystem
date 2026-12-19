# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 23.23 | n/a | 10.00 | n/a | 232.3% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 23.23 to 23.23 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 23.23 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 2079856, handoff_in 2079856, handoff_dropped 0, unowned 4, rx_only_frames 1197213, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 377, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 3397639, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 279018, handoff_in 218777, handoff_dropped 0, unowned 0, rx_only_frames 142053, ring_high_water 377, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 2901179, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 268060, handoff_in 235351, handoff_dropped 0, unowned 2, rx_only_frames 141586, ring_high_water 261, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 3059793, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 213499, handoff_in 303470, handoff_dropped 0, unowned 0, rx_only_frames 129256, ring_high_water 347, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3591384, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 219012, handoff_in 341266, handoff_dropped 0, unowned 0, rx_only_frames 152349, ring_high_water 237, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 3237403, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 270232, handoff_in 291466, handoff_dropped 0, unowned 0, rx_only_frames 182782, ring_high_water 277, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2664815, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 277779, handoff_in 169530, handoff_dropped 0, unowned 0, rx_only_frames 159948, ring_high_water 283, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 2967426, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 278756, handoff_in 302565, handoff_dropped 0, unowned 0, rx_only_frames 172283, ring_high_water 290, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 3370030, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 273500, handoff_in 217431, handoff_dropped 0, unowned 2, rx_only_frames 116956, ring_high_water 319, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 9231111, handoff_in 9231111, handoff_dropped 0, unowned 4, rx_only_frames 5269912, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 852, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5157292, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1178749, handoff_in 1147704, handoff_dropped 0, unowned 0, rx_only_frames 621133, ring_high_water 632, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5125817, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1218569, handoff_in 1100157, handoff_dropped 0, unowned 2, rx_only_frames 637097, ring_high_water 655, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5374170, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1102739, handoff_in 1168797, handoff_dropped 0, unowned 0, rx_only_frames 642871, ring_high_water 628, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5471777, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1051792, handoff_in 1219995, handoff_dropped 0, unowned 0, rx_only_frames 624011, ring_high_water 674, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5387652, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1175052, handoff_in 1187392, handoff_dropped 0, unowned 0, rx_only_frames 727646, ring_high_water 560, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5506320, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1118293, handoff_in 1201631, handoff_dropped 0, unowned 0, rx_only_frames 652467, ring_high_water 483, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5128546, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1200401, handoff_in 1098687, handoff_dropped 0, unowned 0, rx_only_frames 691715, ring_high_water 852, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5332910, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1185516, handoff_in 1106748, handoff_dropped 0, unowned 2, rx_only_frames 672972, ring_high_water 558, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 8328748, handoff_in 8328748, handoff_dropped 0, unowned 4, rx_only_frames 4701386, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 703, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5373823, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1001007, handoff_in 1103160, handoff_dropped 0, unowned 0, rx_only_frames 561175, ring_high_water 519, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5278867, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1047658, handoff_in 1024767, handoff_dropped 0, unowned 2, rx_only_frames 554896, ring_high_water 688, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5286794, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1082736, handoff_in 997117, handoff_dropped 0, unowned 0, rx_only_frames 634053, ring_high_water 605, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5406515, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 959096, handoff_in 1058952, handoff_dropped 0, unowned 0, rx_only_frames 512091, ring_high_water 651, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5258263, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1090308, handoff_in 1036278, handoff_dropped 0, unowned 0, rx_only_frames 646838, ring_high_water 629, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5251161, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1101607, handoff_in 1046828, handoff_dropped 0, unowned 0, rx_only_frames 634279, ring_high_water 703, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5253603, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 977064, handoff_in 1054430, handoff_dropped 0, unowned 0, rx_only_frames 551444, ring_high_water 539, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5281529, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1069272, handoff_in 1007216, handoff_dropped 0, unowned 2, rx_only_frames 606610, ring_high_water 543, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 725432 session sides of 18 KiB (budget 12751 MiB of 14865 MiB available); --memory-limit SIZE or off changes it | ceiling 725432 session sides of 18 KiB (budget 12751 MiB of 14865 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1478 probes, least available 14717 MiB, process grew 114 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 722439 session sides of 18 KiB (budget 12699 MiB of 14805 MiB available); --memory-limit SIZE or off changes it | ceiling 722439 session sides of 18 KiB (budget 12699 MiB of 14805 MiB available), peak live 128, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1470 probes, least available 14702 MiB, process grew 207 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 725190 session sides of 18 KiB (budget 12747 MiB of 14861 MiB available); --memory-limit SIZE or off changes it | ceiling 725190 session sides of 18 KiB (budget 12747 MiB of 14861 MiB available), peak live 511, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1469 probes, least available 14313 MiB, process grew 597 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 8.7, guest CPU busy 47.7%, steal 0.0%, passed True
- af_xdp throughput 64: load 9.52, guest CPU busy 86.3%, steal 0.0%, passed True
- af_xdp throughput 256: load 10.0, guest CPU busy 91.6%, steal 0.1%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
