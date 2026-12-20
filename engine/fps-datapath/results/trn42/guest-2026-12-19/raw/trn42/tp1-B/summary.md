# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 31.3 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 23.36 | n/a | 10.00 | n/a | 233.6% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 23.36 to 23.36 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 23.36 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 1335793, handoff_in 1335793, handoff_dropped 0, unowned 3, rx_only_frames 807970, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 318, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 3249411, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 143732, handoff_in 305265, handoff_dropped 0, unowned 0, rx_only_frames 100333, ring_high_water 302, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3242771, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 162234, handoff_in 174673, handoff_dropped 0, unowned 0, rx_only_frames 105939, ring_high_water 261, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2667534, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 180452, handoff_in 176904, handoff_dropped 0, unowned 0, rx_only_frames 98275, ring_high_water 318, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3120365, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 156280, handoff_in 124688, handoff_dropped 0, unowned 0, rx_only_frames 96261, ring_high_water 308, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2898259, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 186394, handoff_in 136574, handoff_dropped 0, unowned 1, rx_only_frames 91016, ring_high_water 284, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 3130491, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 166792, handoff_in 120890, handoff_dropped 0, unowned 0, rx_only_frames 93183, ring_high_water 237, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3304202, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 167266, handoff_in 112324, handoff_dropped 0, unowned 2, rx_only_frames 104772, ring_high_water 257, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2779431, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 172643, handoff_in 184475, handoff_dropped 0, unowned 0, rx_only_frames 118191, ring_high_water 296, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 9214238, handoff_in 9214238, handoff_dropped 0, unowned 3, rx_only_frames 5064793, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 693, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5212818, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1119932, handoff_in 1186850, handoff_dropped 0, unowned 0, rx_only_frames 646831, ring_high_water 546, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5488872, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1112760, handoff_in 1123321, handoff_dropped 0, unowned 0, rx_only_frames 592090, ring_high_water 553, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5276397, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1214782, handoff_in 1143579, handoff_dropped 0, unowned 0, rx_only_frames 650808, ring_high_water 596, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5279950, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1184423, handoff_in 1166635, handoff_dropped 0, unowned 0, rx_only_frames 662444, ring_high_water 693, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5453584, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1114376, handoff_in 1167577, handoff_dropped 0, unowned 1, rx_only_frames 607801, ring_high_water 602, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5332795, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1172696, handoff_in 1128673, handoff_dropped 0, unowned 0, rx_only_frames 615769, ring_high_water 631, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5212877, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1121508, handoff_in 1150058, handoff_dropped 0, unowned 2, rx_only_frames 644037, ring_high_water 550, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5412560, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1173761, handoff_in 1147545, handoff_dropped 0, unowned 0, rx_only_frames 645013, ring_high_water 584, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 8351425, handoff_in 8351425, handoff_dropped 0, unowned 3, rx_only_frames 4646334, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 842, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5280551, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1036224, handoff_in 1024932, handoff_dropped 0, unowned 0, rx_only_frames 565786, ring_high_water 761, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5236262, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1007799, handoff_in 1024107, handoff_dropped 0, unowned 0, rx_only_frames 555749, ring_high_water 815, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5453596, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1091575, handoff_in 1069116, handoff_dropped 0, unowned 0, rx_only_frames 595880, ring_high_water 842, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5402600, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1070711, handoff_in 1065252, handoff_dropped 0, unowned 0, rx_only_frames 631655, ring_high_water 684, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5324232, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 982405, handoff_in 1077638, handoff_dropped 0, unowned 1, rx_only_frames 565197, ring_high_water 590, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5358802, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1082743, handoff_in 1029175, handoff_dropped 0, unowned 0, rx_only_frames 550144, ring_high_water 735, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5400549, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1030542, handoff_in 1044453, handoff_dropped 0, unowned 2, rx_only_frames 602661, ring_high_water 612, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5271148, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1049426, handoff_in 1016752, handoff_dropped 0, unowned 0, rx_only_frames 579262, ring_high_water 573, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 1519726 session sides of 18 KiB (budget 26713 MiB of 30822 MiB available); --memory-limit SIZE or off changes it | ceiling 1519726 session sides of 18 KiB (budget 26713 MiB of 30822 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1478 probes, least available 30688 MiB, process grew 111 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 1517660 session sides of 18 KiB (budget 26677 MiB of 30781 MiB available); --memory-limit SIZE or off changes it | ceiling 1517660 session sides of 18 KiB (budget 26677 MiB of 30781 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1456 probes, least available 30624 MiB, process grew 206 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 1517649 session sides of 18 KiB (budget 26677 MiB of 30781 MiB available); --memory-limit SIZE or off changes it | ceiling 1517649 session sides of 18 KiB (budget 26677 MiB of 30781 MiB available), peak live 511, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1485 probes, least available 30248 MiB, process grew 606 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 10.44, guest CPU busy 44.7%, steal 0.1%, passed True
- af_xdp throughput 64: load 11.07, guest CPU busy 86.0%, steal 0.0%, passed True
- af_xdp throughput 256: load 11.48, guest CPU busy 90.5%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
