# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 22.65 | n/a | 10.00 | n/a | 226.5% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 22.65 to 22.65 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 22.65 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 3831382, handoff_in 3831382, handoff_dropped 0, unowned 4, rx_only_frames 2179057, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 330, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 3418786, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 496334, handoff_in 431687, handoff_dropped 0, unowned 0, rx_only_frames 273336, ring_high_water 330, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3910991, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 503951, handoff_in 422443, handoff_dropped 0, unowned 2, rx_only_frames 252640, ring_high_water 299, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 3845254, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 511725, handoff_in 455551, handoff_dropped 0, unowned 0, rx_only_frames 312532, ring_high_water 240, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3437067, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 419264, handoff_in 557527, handoff_dropped 0, unowned 0, rx_only_frames 259047, ring_high_water 317, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 3803885, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 445158, handoff_in 547711, handoff_dropped 0, unowned 0, rx_only_frames 284596, ring_high_water 287, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 3505841, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 478250, handoff_in 362136, handoff_dropped 0, unowned 0, rx_only_frames 274654, ring_high_water 274, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3683918, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 465267, handoff_in 540770, handoff_dropped 0, unowned 0, rx_only_frames 237461, ring_high_water 316, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 3173860, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 511433, handoff_in 513557, handoff_dropped 0, unowned 2, rx_only_frames 284791, ring_high_water 316, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 8379759, handoff_in 8379759, handoff_dropped 0, unowned 4, rx_only_frames 4755447, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 705, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5289410, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1058061, handoff_in 1013644, handoff_dropped 0, unowned 0, rx_only_frames 566370, ring_high_water 562, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5290648, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1113561, handoff_in 1052369, handoff_dropped 0, unowned 2, rx_only_frames 598945, ring_high_water 705, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5409609, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1068214, handoff_in 1064440, handoff_dropped 0, unowned 0, rx_only_frames 649380, ring_high_water 542, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5416230, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 966395, handoff_in 1112146, handoff_dropped 0, unowned 0, rx_only_frames 568753, ring_high_water 588, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5173601, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1078574, handoff_in 1007251, handoff_dropped 0, unowned 0, rx_only_frames 645560, ring_high_water 649, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5095309, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1104452, handoff_in 1011188, handoff_dropped 0, unowned 0, rx_only_frames 638330, ring_high_water 564, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5313141, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 964279, handoff_in 1094566, handoff_dropped 0, unowned 0, rx_only_frames 518093, ring_high_water 661, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5218969, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1026223, handoff_in 1024155, handoff_dropped 0, unowned 2, rx_only_frames 570016, ring_high_water 641, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 7876118, handoff_in 7876118, handoff_dropped 0, unowned 4, rx_only_frames 4512328, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 764, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5179919, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1026447, handoff_in 972202, handoff_dropped 0, unowned 0, rx_only_frames 584687, ring_high_water 674, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5155692, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1062328, handoff_in 982574, handoff_dropped 0, unowned 2, rx_only_frames 555262, ring_high_water 545, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5230708, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 940138, handoff_in 1007207, handoff_dropped 0, unowned 0, rx_only_frames 552580, ring_high_water 636, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5320712, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 943389, handoff_in 999909, handoff_dropped 0, unowned 0, rx_only_frames 563837, ring_high_water 533, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5255047, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 971108, handoff_in 1043450, handoff_dropped 0, unowned 0, rx_only_frames 554110, ring_high_water 656, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5197910, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1051744, handoff_in 921290, handoff_dropped 0, unowned 0, rx_only_frames 621007, ring_high_water 635, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5239021, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 906960, handoff_in 1018246, handoff_dropped 0, unowned 0, rx_only_frames 523793, ring_high_water 764, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5160235, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 974004, handoff_in 931240, handoff_dropped 0, unowned 2, rx_only_frames 557052, ring_high_water 627, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 724979 session sides of 18 KiB (budget 12743 MiB of 14856 MiB available); --memory-limit SIZE or off changes it | ceiling 724979 session sides of 18 KiB (budget 12743 MiB of 14856 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1475 probes, least available 14686 MiB, process grew 125 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 724031 session sides of 18 KiB (budget 12727 MiB of 14837 MiB available); --memory-limit SIZE or off changes it | ceiling 724031 session sides of 18 KiB (budget 12727 MiB of 14837 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1456 probes, least available 14685 MiB, process grew 226 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 724524 session sides of 18 KiB (budget 12735 MiB of 14847 MiB available); --memory-limit SIZE or off changes it | ceiling 724524 session sides of 18 KiB (budget 12735 MiB of 14847 MiB available), peak live 510, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1469 probes, least available 14295 MiB, process grew 616 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 9.54, guest CPU busy 55.8%, steal 0.0%, passed True
- af_xdp throughput 64: load 9.49, guest CPU busy 87.5%, steal 0.0%, passed True
- af_xdp throughput 256: load 9.45, guest CPU busy 92.2%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
