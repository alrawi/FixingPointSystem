# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 31.3 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 23.38 | n/a | 10.00 | n/a | 233.8% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 23.38 to 23.38 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 23.38 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 1380800, handoff_in 1380800, handoff_dropped 0, unowned 3, rx_only_frames 801786, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 314, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 2946429, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 169501, handoff_in 202503, handoff_dropped 0, unowned 0, rx_only_frames 90371, ring_high_water 249, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3315077, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 159287, handoff_in 147703, handoff_dropped 0, unowned 0, rx_only_frames 92524, ring_high_water 292, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2923941, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 170675, handoff_in 169753, handoff_dropped 0, unowned 0, rx_only_frames 102085, ring_high_water 314, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3110861, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 153175, handoff_in 159377, handoff_dropped 0, unowned 0, rx_only_frames 95461, ring_high_water 285, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 3336957, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 209755, handoff_in 64018, handoff_dropped 0, unowned 1, rx_only_frames 83632, ring_high_water 268, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 3278076, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 200449, handoff_in 175666, handoff_dropped 0, unowned 0, rx_only_frames 123793, ring_high_water 314, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 2999001, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 160064, handoff_in 193863, handoff_dropped 0, unowned 2, rx_only_frames 110366, ring_high_water 275, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2711693, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 157894, handoff_in 267917, handoff_dropped 0, unowned 0, rx_only_frames 103554, ring_high_water 250, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 9290276, handoff_in 9290276, handoff_dropped 0, unowned 3, rx_only_frames 5134850, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 798, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5306753, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1258641, handoff_in 1133755, handoff_dropped 0, unowned 0, rx_only_frames 673617, ring_high_water 658, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5445117, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1081637, handoff_in 1200438, handoff_dropped 0, unowned 0, rx_only_frames 657485, ring_high_water 738, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5373030, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1214930, handoff_in 1147739, handoff_dropped 0, unowned 0, rx_only_frames 674507, ring_high_water 798, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5325652, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1182118, handoff_in 1154161, handoff_dropped 0, unowned 0, rx_only_frames 670506, ring_high_water 543, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5401433, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1036702, handoff_in 1225777, handoff_dropped 0, unowned 1, rx_only_frames 550179, ring_high_water 629, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5278089, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1183156, handoff_in 1148670, handoff_dropped 0, unowned 0, rx_only_frames 629574, ring_high_water 542, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5265163, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1162477, handoff_in 1147409, handoff_dropped 0, unowned 2, rx_only_frames 647602, ring_high_water 641, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5247226, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1170615, handoff_in 1132327, handoff_dropped 0, unowned 0, rx_only_frames 631380, ring_high_water 655, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 8378252, handoff_in 8378252, handoff_dropped 0, unowned 3, rx_only_frames 4684185, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 916, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5257415, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1036948, handoff_in 1034803, handoff_dropped 0, unowned 0, rx_only_frames 576976, ring_high_water 735, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5254389, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 995209, handoff_in 1011632, handoff_dropped 0, unowned 0, rx_only_frames 566363, ring_high_water 617, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5295574, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1030187, handoff_in 1072925, handoff_dropped 0, unowned 0, rx_only_frames 546583, ring_high_water 662, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5264681, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1121909, handoff_in 1047842, handoff_dropped 0, unowned 0, rx_only_frames 676365, ring_high_water 916, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5218791, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1041474, handoff_in 1069596, handoff_dropped 0, unowned 1, rx_only_frames 558865, ring_high_water 590, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5181055, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1125387, handoff_in 1031774, handoff_dropped 0, unowned 0, rx_only_frames 570275, ring_high_water 680, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5346475, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 998149, handoff_in 1075224, handoff_dropped 0, unowned 2, rx_only_frames 607848, ring_high_water 680, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5266328, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1028989, handoff_in 1034456, handoff_dropped 0, unowned 0, rx_only_frames 580910, ring_high_water 882, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 1516199 session sides of 18 KiB (budget 26651 MiB of 30751 MiB available); --memory-limit SIZE or off changes it | ceiling 1516199 session sides of 18 KiB (budget 26651 MiB of 30751 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1478 probes, least available 30665 MiB, process grew 115 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 1515937 session sides of 18 KiB (budget 26647 MiB of 30746 MiB available); --memory-limit SIZE or off changes it | ceiling 1515937 session sides of 18 KiB (budget 26647 MiB of 30746 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1457 probes, least available 30619 MiB, process grew 206 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 1518428 session sides of 18 KiB (budget 26691 MiB of 30796 MiB available); --memory-limit SIZE or off changes it | ceiling 1518428 session sides of 18 KiB (budget 26691 MiB of 30796 MiB available), peak live 510, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1482 probes, least available 30239 MiB, process grew 600 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 7.67, guest CPU busy 45.6%, steal 0.1%, passed True
- af_xdp throughput 64: load 8.17, guest CPU busy 86.0%, steal 0.0%, passed True
- af_xdp throughput 256: load 8.52, guest CPU busy 90.5%, steal 0.1%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
