# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 22.36 | n/a | 10.00 | n/a | 223.6% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 22.36 to 22.36 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 22.36 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 287740, handoff_in 287740, handoff_dropped 0, unowned 4, rx_only_frames 151272, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 303, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 3461591, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 37146, handoff_in 56122, handoff_dropped 0, unowned 0, rx_only_frames 22860, ring_high_water 235, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 2938655, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 29935, handoff_in 32652, handoff_dropped 0, unowned 2, rx_only_frames 13770, ring_high_water 199, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2675564, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 42377, handoff_in 42274, handoff_dropped 0, unowned 0, rx_only_frames 16011, ring_high_water 209, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 2591981, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 49738, handoff_in 27061, handoff_dropped 0, unowned 0, rx_only_frames 23685, ring_high_water 213, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2543196, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 19059, handoff_in 54958, handoff_dropped 0, unowned 0, rx_only_frames 16287, ring_high_water 189, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2725876, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 49314, handoff_in 25989, handoff_dropped 0, unowned 0, rx_only_frames 28497, ring_high_water 174, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 2675596, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32714, handoff_in 6602, handoff_dropped 0, unowned 0, rx_only_frames 19763, ring_high_water 186, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2752254, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 27457, handoff_in 42082, handoff_dropped 0, unowned 2, rx_only_frames 10399, ring_high_water 303, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 7739167, handoff_in 7739167, handoff_dropped 0, unowned 4, rx_only_frames 4398154, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 820, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5126920, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 985553, handoff_in 979224, handoff_dropped 0, unowned 0, rx_only_frames 543111, ring_high_water 519, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5047452, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 972396, handoff_in 963445, handoff_dropped 0, unowned 2, rx_only_frames 501167, ring_high_water 682, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5139612, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 923802, handoff_in 974649, handoff_dropped 0, unowned 0, rx_only_frames 566087, ring_high_water 597, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5107125, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 956951, handoff_in 952264, handoff_dropped 0, unowned 0, rx_only_frames 544547, ring_high_water 584, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5240795, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1005357, handoff_in 955122, handoff_dropped 0, unowned 0, rx_only_frames 601481, ring_high_water 534, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5036715, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1015703, handoff_in 940764, handoff_dropped 0, unowned 0, rx_only_frames 577009, ring_high_water 543, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 4953114, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 957392, handoff_in 974903, handoff_dropped 0, unowned 0, rx_only_frames 509162, ring_high_water 820, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5006023, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 922013, handoff_in 998796, handoff_dropped 0, unowned 2, rx_only_frames 555590, ring_high_water 563, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 6981847, handoff_in 6981847, handoff_dropped 0, unowned 4, rx_only_frames 4020534, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 769, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5080263, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 916005, handoff_in 838211, handoff_dropped 0, unowned 0, rx_only_frames 517515, ring_high_water 614, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5075625, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 977024, handoff_in 854532, handoff_dropped 0, unowned 2, rx_only_frames 534193, ring_high_water 521, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5127190, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 842149, handoff_in 905486, handoff_dropped 0, unowned 0, rx_only_frames 523673, ring_high_water 591, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5093155, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 818296, handoff_in 846080, handoff_dropped 0, unowned 0, rx_only_frames 455272, ring_high_water 736, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5205548, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 887336, handoff_in 872726, handoff_dropped 0, unowned 0, rx_only_frames 541563, ring_high_water 569, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5161453, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 885275, handoff_in 910518, handoff_dropped 0, unowned 0, rx_only_frames 526067, ring_high_water 769, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5085091, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 802413, handoff_in 902103, handoff_dropped 0, unowned 0, rx_only_frames 440025, ring_high_water 664, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5082784, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 853349, handoff_in 852191, handoff_dropped 0, unowned 2, rx_only_frames 482226, ring_high_water 484, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 721295 session sides of 18 KiB (budget 12679 MiB of 14782 MiB available); --memory-limit SIZE or off changes it | ceiling 721295 session sides of 18 KiB (budget 12679 MiB of 14782 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1482 probes, least available 14664 MiB, process grew 117 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 720173 session sides of 18 KiB (budget 12659 MiB of 14760 MiB available); --memory-limit SIZE or off changes it | ceiling 720173 session sides of 18 KiB (budget 12659 MiB of 14760 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1453 probes, least available 14614 MiB, process grew 207 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 720592 session sides of 18 KiB (budget 12666 MiB of 14768 MiB available); --memory-limit SIZE or off changes it | ceiling 720592 session sides of 18 KiB (budget 12666 MiB of 14768 MiB available), peak live 510, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1470 probes, least available 14233 MiB, process grew 603 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 5.41, guest CPU busy 39.9%, steal 0.0%, passed True
- af_xdp throughput 64: load 6.97, guest CPU busy 85.2%, steal 0.1%, passed True
- af_xdp throughput 256: load 8.03, guest CPU busy 90.6%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
