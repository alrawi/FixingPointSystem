# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 22.47 | n/a | 10.00 | n/a | 224.7% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 22.47 to 22.47 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 22.47 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 8579, handoff_in 8579, handoff_dropped 0, unowned 4, rx_only_frames 4954, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 2, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 2789696, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1084, handoff_in 1099, handoff_dropped 0, unowned 0, rx_only_frames 618, ring_high_water 2, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 2726071, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1097, handoff_in 1091, handoff_dropped 0, unowned 2, rx_only_frames 625, ring_high_water 2, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2567823, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1067, handoff_in 1028, handoff_dropped 0, unowned 0, rx_only_frames 618, ring_high_water 2, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 2653681, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1024, handoff_in 1047, handoff_dropped 0, unowned 0, rx_only_frames 606, ring_high_water 2, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2642712, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1108, handoff_in 1066, handoff_dropped 0, unowned 0, rx_only_frames 625, ring_high_water 2, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2387524, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1080, handoff_in 927, handoff_dropped 0, unowned 0, rx_only_frames 620, ring_high_water 2, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 2866815, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1056, handoff_in 1136, handoff_dropped 0, unowned 0, rx_only_frames 623, ring_high_water 2, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 3000579, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1063, handoff_in 1185, handoff_dropped 0, unowned 2, rx_only_frames 619, ring_high_water 2, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 7998148, handoff_in 7998148, handoff_dropped 0, unowned 4, rx_only_frames 4514833, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 795, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5120723, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 988555, handoff_in 1053880, handoff_dropped 0, unowned 0, rx_only_frames 514175, ring_high_water 650, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5015287, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1045704, handoff_in 1027525, handoff_dropped 0, unowned 2, rx_only_frames 576531, ring_high_water 657, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5104538, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 992652, handoff_in 999841, handoff_dropped 0, unowned 0, rx_only_frames 572697, ring_high_water 795, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 4966733, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 986065, handoff_in 969427, handoff_dropped 0, unowned 0, rx_only_frames 559720, ring_high_water 500, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5075878, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1081892, handoff_in 981543, handoff_dropped 0, unowned 0, rx_only_frames 647484, ring_high_water 620, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5078516, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 951891, handoff_in 1007301, handoff_dropped 0, unowned 0, rx_only_frames 562624, ring_high_water 736, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5157772, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 965928, handoff_in 1004361, handoff_dropped 0, unowned 0, rx_only_frames 529389, ring_high_water 568, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5058779, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 985461, handoff_in 954270, handoff_dropped 0, unowned 2, rx_only_frames 552213, ring_high_water 611, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 7482912, handoff_in 7482912, handoff_dropped 0, unowned 4, rx_only_frames 4225609, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 954, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5039130, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 926928, handoff_in 903463, handoff_dropped 0, unowned 0, rx_only_frames 477642, ring_high_water 584, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5087686, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 982316, handoff_in 980133, handoff_dropped 0, unowned 2, rx_only_frames 545766, ring_high_water 488, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5247553, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 903457, handoff_in 1011537, handoff_dropped 0, unowned 0, rx_only_frames 545324, ring_high_water 954, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5155343, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 903958, handoff_in 895891, handoff_dropped 0, unowned 0, rx_only_frames 525069, ring_high_water 797, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5120156, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1028884, handoff_in 918719, handoff_dropped 0, unowned 0, rx_only_frames 574219, ring_high_water 514, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5079847, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 949694, handoff_in 985908, handoff_dropped 0, unowned 0, rx_only_frames 546183, ring_high_water 504, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5023541, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 873470, handoff_in 918797, handoff_dropped 0, unowned 0, rx_only_frames 490785, ring_high_water 671, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5027334, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 914205, handoff_in 868464, handoff_dropped 0, unowned 2, rx_only_frames 520621, ring_high_water 721, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 721365 session sides of 18 KiB (budget 12680 MiB of 14784 MiB available); --memory-limit SIZE or off changes it | ceiling 721365 session sides of 18 KiB (budget 12680 MiB of 14784 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1485 probes, least available 14657 MiB, process grew 110 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 719906 session sides of 18 KiB (budget 12654 MiB of 14754 MiB available); --memory-limit SIZE or off changes it | ceiling 719906 session sides of 18 KiB (budget 12654 MiB of 14754 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1453 probes, least available 14619 MiB, process grew 211 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 720091 session sides of 18 KiB (budget 12657 MiB of 14758 MiB available); --memory-limit SIZE or off changes it | ceiling 720091 session sides of 18 KiB (budget 12657 MiB of 14758 MiB available), peak live 510, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1480 probes, least available 14223 MiB, process grew 601 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 8.01, guest CPU busy 38.4%, steal 0.0%, passed True
- af_xdp throughput 64: load 8.86, guest CPU busy 85.2%, steal 0.1%, passed True
- af_xdp throughput 256: load 9.23, guest CPU busy 90.0%, steal 0.1%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
