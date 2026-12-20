# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 31.3 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 23.18 | n/a | 10.00 | n/a | 231.8% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 23.18 to 23.18 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 23.18 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 483251, handoff_in 483251, handoff_dropped 0, unowned 3, rx_only_frames 271173, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 381, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 2871115, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 65916, handoff_in 28692, handoff_dropped 0, unowned 0, rx_only_frames 33630, ring_high_water 170, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3165338, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 58450, handoff_in 63136, handoff_dropped 0, unowned 0, rx_only_frames 39315, ring_high_water 214, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2996730, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 64374, handoff_in 73348, handoff_dropped 0, unowned 0, rx_only_frames 29147, ring_high_water 184, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3099494, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 44649, handoff_in 70423, handoff_dropped 0, unowned 0, rx_only_frames 20419, ring_high_water 381, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2508727, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 52845, handoff_in 91707, handoff_dropped 0, unowned 1, rx_only_frames 23786, ring_high_water 214, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2776321, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 51822, handoff_in 88770, handoff_dropped 0, unowned 0, rx_only_frames 48414, ring_high_water 220, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3160893, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 67023, handoff_in 20013, handoff_dropped 0, unowned 2, rx_only_frames 40600, ring_high_water 179, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2360020, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 78172, handoff_in 47162, handoff_dropped 0, unowned 0, rx_only_frames 35862, ring_high_water 289, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 9000509, handoff_in 9000509, handoff_dropped 0, unowned 3, rx_only_frames 4830835, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 765, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5142261, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1153269, handoff_in 1094362, handoff_dropped 0, unowned 0, rx_only_frames 642159, ring_high_water 507, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5284518, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1105070, handoff_in 1120814, handoff_dropped 0, unowned 0, rx_only_frames 604037, ring_high_water 668, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5059582, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1131539, handoff_in 1154724, handoff_dropped 0, unowned 0, rx_only_frames 588468, ring_high_water 765, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5284145, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1181417, handoff_in 1123591, handoff_dropped 0, unowned 0, rx_only_frames 633141, ring_high_water 548, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5299726, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1078152, handoff_in 1135686, handoff_dropped 0, unowned 1, rx_only_frames 577294, ring_high_water 618, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5119971, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1133296, handoff_in 1122027, handoff_dropped 0, unowned 0, rx_only_frames 563918, ring_high_water 586, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5232342, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1078922, handoff_in 1121906, handoff_dropped 0, unowned 2, rx_only_frames 600555, ring_high_water 594, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5230230, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1138844, handoff_in 1127399, handoff_dropped 0, unowned 0, rx_only_frames 621263, ring_high_water 522, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 8165054, handoff_in 8165054, handoff_dropped 0, unowned 3, rx_only_frames 4436361, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 743, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5275873, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1018030, handoff_in 1052503, handoff_dropped 0, unowned 0, rx_only_frames 549251, ring_high_water 529, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5302035, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 980710, handoff_in 1001119, handoff_dropped 0, unowned 0, rx_only_frames 526760, ring_high_water 726, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5345670, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1083374, handoff_in 1019934, handoff_dropped 0, unowned 0, rx_only_frames 604853, ring_high_water 743, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5351913, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1071611, handoff_in 1086979, handoff_dropped 0, unowned 0, rx_only_frames 636318, ring_high_water 677, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5268882, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 964046, handoff_in 1023747, handoff_dropped 0, unowned 1, rx_only_frames 494606, ring_high_water 704, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5229946, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1069241, handoff_in 982592, handoff_dropped 0, unowned 0, rx_only_frames 520171, ring_high_water 689, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5301489, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 994269, handoff_in 989546, handoff_dropped 0, unowned 2, rx_only_frames 568564, ring_high_water 638, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5256401, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 983773, handoff_in 1008634, handoff_dropped 0, unowned 0, rx_only_frames 535838, ring_high_water 541, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 1518497 session sides of 18 KiB (budget 26692 MiB of 30798 MiB available); --memory-limit SIZE or off changes it | ceiling 1518497 session sides of 18 KiB (budget 26692 MiB of 30798 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1480 probes, least available 30675 MiB, process grew 111 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 1516076 session sides of 18 KiB (budget 26649 MiB of 30749 MiB available); --memory-limit SIZE or off changes it | ceiling 1516076 session sides of 18 KiB (budget 26649 MiB of 30749 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1461 probes, least available 30614 MiB, process grew 203 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 1517231 session sides of 18 KiB (budget 26670 MiB of 30772 MiB available); --memory-limit SIZE or off changes it | ceiling 1517231 session sides of 18 KiB (budget 26670 MiB of 30772 MiB available), peak live 510, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1482 probes, least available 30231 MiB, process grew 607 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 10.13, guest CPU busy 39.1%, steal 0.1%, passed True
- af_xdp throughput 64: load 9.41, guest CPU busy 83.9%, steal 0.0%, passed True
- af_xdp throughput 256: load 8.23, guest CPU busy 90.3%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
