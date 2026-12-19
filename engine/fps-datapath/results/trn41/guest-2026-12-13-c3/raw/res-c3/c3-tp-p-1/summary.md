# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 23.19 | n/a | 10.00 | n/a | 231.9% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 23.19 to 23.19 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 23.19 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 1954185, handoff_in 1954185, handoff_dropped 0, unowned 4, rx_only_frames 1128994, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 375, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 2864019, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 254534, handoff_in 201356, handoff_dropped 0, unowned 0, rx_only_frames 134419, ring_high_water 344, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3024717, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 273203, handoff_in 223579, handoff_dropped 0, unowned 2, rx_only_frames 165152, ring_high_water 269, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 3428249, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 276410, handoff_in 173354, handoff_dropped 0, unowned 0, rx_only_frames 149556, ring_high_water 332, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3419417, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 226355, handoff_in 277950, handoff_dropped 0, unowned 0, rx_only_frames 137841, ring_high_water 258, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 3017910, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 251764, handoff_in 241707, handoff_dropped 0, unowned 0, rx_only_frames 152246, ring_high_water 284, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 3327825, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 228533, handoff_in 254772, handoff_dropped 0, unowned 0, rx_only_frames 140176, ring_high_water 375, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3147531, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 230135, handoff_in 281929, handoff_dropped 0, unowned 0, rx_only_frames 132377, ring_high_water 312, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2934347, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 213251, handoff_in 299538, handoff_dropped 0, unowned 2, rx_only_frames 117227, ring_high_water 269, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 9169502, handoff_in 9169502, handoff_dropped 0, unowned 4, rx_only_frames 5154313, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 633, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5315050, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1169714, handoff_in 1137939, handoff_dropped 0, unowned 0, rx_only_frames 595838, ring_high_water 548, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5290795, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1132054, handoff_in 1131642, handoff_dropped 0, unowned 2, rx_only_frames 632023, ring_high_water 537, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5458258, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1133044, handoff_in 1189241, handoff_dropped 0, unowned 0, rx_only_frames 646190, ring_high_water 555, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5391621, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1085445, handoff_in 1165730, handoff_dropped 0, unowned 0, rx_only_frames 626808, ring_high_water 625, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5444374, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1180133, handoff_in 1171684, handoff_dropped 0, unowned 0, rx_only_frames 722118, ring_high_water 522, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5211881, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1145204, handoff_in 1149141, handoff_dropped 0, unowned 0, rx_only_frames 660627, ring_high_water 633, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5279879, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1170318, handoff_in 1098481, handoff_dropped 0, unowned 0, rx_only_frames 642595, ring_high_water 594, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5137735, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1153590, handoff_in 1125644, handoff_dropped 0, unowned 2, rx_only_frames 628114, ring_high_water 570, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 9051184, handoff_in 9051184, handoff_dropped 0, unowned 4, rx_only_frames 5191164, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 727, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5295847, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1121580, handoff_in 1117385, handoff_dropped 0, unowned 0, rx_only_frames 635818, ring_high_water 584, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5262451, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1180006, handoff_in 1113397, handoff_dropped 0, unowned 2, rx_only_frames 666917, ring_high_water 604, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5259974, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1183536, handoff_in 1128285, handoff_dropped 0, unowned 0, rx_only_frames 712262, ring_high_water 580, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5346011, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1073392, handoff_in 1183624, handoff_dropped 0, unowned 0, rx_only_frames 609484, ring_high_water 561, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5352293, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1183770, handoff_in 1154488, handoff_dropped 0, unowned 0, rx_only_frames 702581, ring_high_water 682, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5267206, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1150269, handoff_in 1147383, handoff_dropped 0, unowned 0, rx_only_frames 652298, ring_high_water 727, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5358059, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1022683, handoff_in 1144224, handoff_dropped 0, unowned 0, rx_only_frames 598137, ring_high_water 698, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5242416, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1135948, handoff_in 1062398, handoff_dropped 0, unowned 2, rx_only_frames 613667, ring_high_water 658, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 725109 session sides of 18 KiB (budget 12746 MiB of 14859 MiB available); --memory-limit SIZE or off changes it | ceiling 725109 session sides of 18 KiB (budget 12746 MiB of 14859 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1480 probes, least available 14717 MiB, process grew 117 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 724197 session sides of 18 KiB (budget 12730 MiB of 14841 MiB available); --memory-limit SIZE or off changes it | ceiling 724197 session sides of 18 KiB (budget 12730 MiB of 14841 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1457 probes, least available 14697 MiB, process grew 204 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 724869 session sides of 18 KiB (budget 12741 MiB of 14854 MiB available); --memory-limit SIZE or off changes it | ceiling 724869 session sides of 18 KiB (budget 12741 MiB of 14854 MiB available), peak live 510, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1464 probes, least available 14306 MiB, process grew 612 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 11.86, guest CPU busy 47.5%, steal 0.1%, passed True
- af_xdp throughput 64: load 11.74, guest CPU busy 87.2%, steal 0.0%, passed True
- af_xdp throughput 256: load 11.76, guest CPU busy 92.0%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
