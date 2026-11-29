# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-43-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 90,026 | n/a | 100,000 | n/a | 90.0% |

Range over the repeats of the ladder (best sustained level of each repeat) and the level that bounds it:

| Benchmark | Backend | Repeats | Range | Sustained level | Lowest failed level above it | Gap | Bracketed |
|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 3 | 89,905 to 90,026 | 90,000 | none | n/a | NO |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 90,026 |

## Failed sessions

- af_xdp session_rate 90000 repeat 3: {'unexpected_reset': 4462}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 90000, all lanes: handoff_out 86353000, handoff_in 86353000, handoff_dropped 0, unowned 4, rx_only_frames 49345484, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12461188, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10790183, handoff_in 10792165, handoff_dropped 0, unowned 0, rx_only_frames 6153913, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12461562, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10808381, handoff_in 10793044, handoff_dropped 0, unowned 2, rx_only_frames 6180108, ring_high_water 69, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12466624, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10806838, handoff_in 10792061, handoff_dropped 0, unowned 0, rx_only_frames 6169351, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12471778, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10798137, handoff_in 10809962, handoff_dropped 0, unowned 0, rx_only_frames 6168994, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12455515, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10757614, handoff_in 10788094, handoff_dropped 0, unowned 0, rx_only_frames 6139890, ring_high_water 88, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12463907, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10788485, handoff_in 10791224, handoff_dropped 0, unowned 0, rx_only_frames 6175389, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12469517, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10795519, handoff_in 10797473, handoff_dropped 0, unowned 0, rx_only_frames 6172978, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12465813, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10807843, handoff_in 10788977, handoff_dropped 0, unowned 2, rx_only_frames 6184861, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 90000, all lanes: handoff_out 86287931, handoff_in 86287931, handoff_dropped 0, unowned 4, rx_only_frames 49310264, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12454606, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10780638, handoff_in 10789694, handoff_dropped 0, unowned 0, rx_only_frames 6149021, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12452641, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10799613, handoff_in 10788378, handoff_dropped 0, unowned 2, rx_only_frames 6175193, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12456104, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10798145, handoff_in 10783087, handoff_dropped 0, unowned 0, rx_only_frames 6165828, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12460141, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10789902, handoff_in 10803145, handoff_dropped 0, unowned 0, rx_only_frames 6164330, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12441278, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10748670, handoff_in 10779048, handoff_dropped 0, unowned 0, rx_only_frames 6135265, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12449774, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10781372, handoff_in 10782357, handoff_dropped 0, unowned 0, rx_only_frames 6171587, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12457535, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10787513, handoff_in 10789142, handoff_dropped 0, unowned 0, rx_only_frames 6168573, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12444051, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10802078, handoff_in 10773080, handoff_dropped 0, unowned 2, rx_only_frames 6180467, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 90000, all lanes: handoff_out 86532207, handoff_in 86532207, handoff_dropped 0, unowned 4, rx_only_frames 49445028, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12485157, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10812215, handoff_in 10816583, handoff_dropped 0, unowned 0, rx_only_frames 6167210, ring_high_water 475, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12467836, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10833018, handoff_in 10801993, handoff_dropped 0, unowned 2, rx_only_frames 6191455, ring_high_water 655, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12484748, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10829367, handoff_in 10808551, handoff_dropped 0, unowned 0, rx_only_frames 6182708, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12497227, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10820237, handoff_in 10835621, handoff_dropped 0, unowned 0, rx_only_frames 6181056, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12490900, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10778372, handoff_in 10820105, handoff_dropped 0, unowned 0, rx_only_frames 6152756, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12492891, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10810747, handoff_in 10814977, handoff_dropped 0, unowned 0, rx_only_frames 6186975, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12501128, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10816089, handoff_in 10826585, handoff_dropped 0, unowned 0, rx_only_frames 6185340, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12486510, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10832162, handoff_in 10807792, handoff_dropped 0, unowned 2, rx_only_frames 6197528, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 90000: both: ceiling 712858 session sides of 18 KiB (budget 12530 MiB of 14613 MiB available); --memory-limit SIZE or off changes it | ceiling 712858 session sides of 18 KiB (budget 12530 MiB of 14613 MiB available), peak live 870, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 12262 probes, least available 14602 MiB
- af_xdp session_rate 90000 repeat 2: both: ceiling 723200 session sides of 18 KiB (budget 12712 MiB of 14821 MiB available); --memory-limit SIZE or off changes it | ceiling 723200 session sides of 18 KiB (budget 12712 MiB of 14821 MiB available), peak live 914, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 12267 probes, least available 14721 MiB
- af_xdp session_rate 90000 repeat 3: both: ceiling 723425 session sides of 18 KiB (budget 12716 MiB of 14825 MiB available); --memory-limit SIZE or off changes it | ceiling 723425 session sides of 18 KiB (budget 12716 MiB of 14825 MiB available), peak live 53465, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 12379 probes, least available 12789 MiB

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 90000 | 870 | 14,613 | 14,602 | 12.9 | 0 | no |
| af_xdp | session_rate 90000 repeat 2 | 914 | 14,821 | 14,721 | 112.0 | 0 | no |
| af_xdp | session_rate 90000 repeat 3 | 53,465 | 14,825 | 12,789 | 39.0 | 0 | no |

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

- af_xdp session_rate 90000: load 10.52, guest CPU busy 92.1%, steal 0.0%, passed True
- af_xdp session_rate 90000 repeat 2: load 11.75, guest CPU busy 91.8%, steal 0.0%, passed True
- af_xdp session_rate 90000 repeat 3: load 12.55, guest CPU busy 91.4%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
