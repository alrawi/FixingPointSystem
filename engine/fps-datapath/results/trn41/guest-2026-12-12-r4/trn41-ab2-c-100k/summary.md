# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 100,058 (top of ladder) | n/a | 100,000 | n/a | 100.1% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 3 | 100,058 to 100,405 | 100,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 100,405 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 100000, all lanes: handoff_out 49102142, handoff_in 49102142, handoff_dropped 0, unowned 4, rx_only_frames 28055878, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 by lane: lane 0: tcp_frames 7070303, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6130543, handoff_in 6127080, handoff_dropped 0, unowned 0, rx_only_frames 3497159, ring_high_water 88, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 7087439, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6145582, handoff_in 6144847, handoff_dropped 0, unowned 2, rx_only_frames 3512760, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 7076239, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6144355, handoff_in 6129127, handoff_dropped 0, unowned 0, rx_only_frames 3506067, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 7081154, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6142092, handoff_in 6142782, handoff_dropped 0, unowned 0, rx_only_frames 3508131, ring_high_water 102, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 7081941, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6119234, handoff_in 6138845, handoff_dropped 0, unowned 0, rx_only_frames 3492675, ring_high_water 180, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 7087479, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6133517, handoff_in 6143825, handoff_dropped 0, unowned 0, rx_only_frames 3511349, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 7085694, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6140145, handoff_in 6138543, handoff_dropped 0, unowned 0, rx_only_frames 3510456, ring_high_water 87, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 7084074, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6146674, handoff_in 6137093, handoff_dropped 0, unowned 2, rx_only_frames 3517281, ring_high_water 87, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 100000, all lanes: handoff_out 49087952, handoff_in 49087952, handoff_dropped 0, unowned 4, rx_only_frames 28045385, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 by lane: lane 0: tcp_frames 7071877, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6127442, handoff_in 6129031, handoff_dropped 0, unowned 0, rx_only_frames 3495766, ring_high_water 78, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 7081188, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6143916, handoff_in 6140649, handoff_dropped 0, unowned 2, rx_only_frames 3510444, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 7073483, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6142699, handoff_in 6128603, handoff_dropped 0, unowned 0, rx_only_frames 3505582, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 7080523, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6139978, handoff_in 6142614, handoff_dropped 0, unowned 0, rx_only_frames 3506462, ring_high_water 88, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 7082211, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6117908, handoff_in 6138825, handoff_dropped 0, unowned 0, rx_only_frames 3492103, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 7075664, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6132763, handoff_in 6133452, handoff_dropped 0, unowned 0, rx_only_frames 3510251, ring_high_water 80, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 7091650, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6137411, handoff_in 6144436, handoff_dropped 0, unowned 0, rx_only_frames 3509308, ring_high_water 87, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 7076239, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6145835, handoff_in 6130342, handoff_dropped 0, unowned 2, rx_only_frames 3515469, ring_high_water 147, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 100000, all lanes: handoff_out 49121406, handoff_in 49121406, handoff_dropped 0, unowned 4, rx_only_frames 28066886, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 by lane: lane 0: tcp_frames 7080067, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6131426, handoff_in 6134870, handoff_dropped 0, unowned 0, rx_only_frames 3498504, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 7085702, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6147886, handoff_in 6142850, handoff_dropped 0, unowned 2, rx_only_frames 3512777, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 7086309, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6145935, handoff_in 6139120, handoff_dropped 0, unowned 0, rx_only_frames 3508072, ring_high_water 74, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 7091464, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6143358, handoff_in 6151903, handoff_dropped 0, unowned 0, rx_only_frames 3509226, ring_high_water 86, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 7082563, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6122568, handoff_in 6137871, handoff_dropped 0, unowned 0, rx_only_frames 3494378, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 7080333, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6137681, handoff_in 6135884, handoff_dropped 0, unowned 0, rx_only_frames 3512929, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 7086407, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6142940, handoff_in 6141152, handoff_dropped 0, unowned 0, rx_only_frames 3511662, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 7087125, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6149612, handoff_in 6137756, handoff_dropped 0, unowned 2, rx_only_frames 3519338, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 100000: both: ceiling 732152 session sides of 18 KiB (budget 12869 MiB of 15001 MiB available); --memory-limit SIZE or off changes it | ceiling 732152 session sides of 18 KiB (budget 12869 MiB of 15001 MiB available), peak live 3396, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6372 probes, least available 14874 MiB, process grew 145 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 100000 repeat 2: both: ceiling 732055 session sides of 18 KiB (budget 12868 MiB of 14999 MiB available); --memory-limit SIZE or off changes it | ceiling 732055 session sides of 18 KiB (budget 12868 MiB of 14999 MiB available), peak live 920, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6371 probes, least available 14914 MiB, process grew 98 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 100000 repeat 3: both: ceiling 731555 session sides of 18 KiB (budget 12859 MiB of 14989 MiB available); --memory-limit SIZE or off changes it | ceiling 731555 session sides of 18 KiB (budget 12859 MiB of 14989 MiB available), peak live 842, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6370 probes, least available 14908 MiB, process grew 100 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 100000 | 3,396 | 15,001 | 14,874 | 38.3 | 0 | no |
| af_xdp | session_rate 100000 repeat 2 | 920 | 14,999 | 14,914 | 94.6 | 0 | no |
| af_xdp | session_rate 100000 repeat 3 | 842 | 14,989 | 14,908 | 98.5 | 0 | no |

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

- af_xdp session_rate 100000: load 12.55, guest CPU busy 93.3%, steal 0.0%, passed True
- af_xdp session_rate 100000 repeat 2: load 12.2, guest CPU busy 93.3%, steal 0.0%, passed True
- af_xdp session_rate 100000 repeat 3: load 12.86, guest CPU busy 93.4%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
