# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 22.60 | n/a | 10.00 | n/a | 226.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 22.60 to 22.60 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 22.60 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 1664058, handoff_in 1664058, handoff_dropped 0, unowned 4, rx_only_frames 881313, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 335, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 3742246, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 211977, handoff_in 281257, handoff_dropped 0, unowned 0, rx_only_frames 106599, ring_high_water 270, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3105239, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 234434, handoff_in 128433, handoff_dropped 0, unowned 2, rx_only_frames 109655, ring_high_water 292, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 3206365, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 210760, handoff_in 230893, handoff_dropped 0, unowned 0, rx_only_frames 123590, ring_high_water 335, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 2793428, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 207598, handoff_in 207279, handoff_dropped 0, unowned 0, rx_only_frames 106018, ring_high_water 284, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2556319, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 206021, handoff_in 180416, handoff_dropped 0, unowned 0, rx_only_frames 108440, ring_high_water 303, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 3356225, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 192095, handoff_in 229154, handoff_dropped 0, unowned 0, rx_only_frames 103358, ring_high_water 277, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3017634, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 210334, handoff_in 186728, handoff_dropped 0, unowned 0, rx_only_frames 122940, ring_high_water 204, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 3057505, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 190839, handoff_in 219898, handoff_dropped 0, unowned 2, rx_only_frames 100713, ring_high_water 300, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 7849169, handoff_in 7849169, handoff_dropped 0, unowned 4, rx_only_frames 4418882, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 728, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5183892, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 968670, handoff_in 991546, handoff_dropped 0, unowned 0, rx_only_frames 497004, ring_high_water 580, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5141721, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 998169, handoff_in 987528, handoff_dropped 0, unowned 2, rx_only_frames 537568, ring_high_water 598, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5288941, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 949321, handoff_in 1036309, handoff_dropped 0, unowned 0, rx_only_frames 581016, ring_high_water 527, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5255893, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 911261, handoff_in 1019334, handoff_dropped 0, unowned 0, rx_only_frames 507602, ring_high_water 536, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5245012, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1004685, handoff_in 979577, handoff_dropped 0, unowned 0, rx_only_frames 602093, ring_high_water 565, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 4941813, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 980022, handoff_in 965755, handoff_dropped 0, unowned 0, rx_only_frames 567984, ring_high_water 692, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 4909289, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1012477, handoff_in 966766, handoff_dropped 0, unowned 0, rx_only_frames 557990, ring_high_water 550, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5114725, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1024564, handoff_in 902354, handoff_dropped 0, unowned 2, rx_only_frames 567625, ring_high_water 728, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 7279028, handoff_in 7279028, handoff_dropped 0, unowned 4, rx_only_frames 4115752, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 661, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5079022, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 957328, handoff_in 888539, handoff_dropped 0, unowned 0, rx_only_frames 505811, ring_high_water 602, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5134999, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 957930, handoff_in 885922, handoff_dropped 0, unowned 2, rx_only_frames 512070, ring_high_water 622, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5113741, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 912156, handoff_in 873449, handoff_dropped 0, unowned 0, rx_only_frames 529923, ring_high_water 611, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5188318, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 855008, handoff_in 908813, handoff_dropped 0, unowned 0, rx_only_frames 479243, ring_high_water 563, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5190188, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 939473, handoff_in 900434, handoff_dropped 0, unowned 0, rx_only_frames 538958, ring_high_water 568, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5255891, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 920915, handoff_in 987696, handoff_dropped 0, unowned 0, rx_only_frames 561262, ring_high_water 623, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5161525, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 829826, handoff_in 913690, handoff_dropped 0, unowned 0, rx_only_frames 469017, ring_high_water 661, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5116112, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 906392, handoff_in 920485, handoff_dropped 0, unowned 2, rx_only_frames 519468, ring_high_water 640, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 721563 session sides of 18 KiB (budget 12683 MiB of 14788 MiB available); --memory-limit SIZE or off changes it | ceiling 721563 session sides of 18 KiB (budget 12683 MiB of 14788 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1473 probes, least available 14642 MiB, process grew 115 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 720458 session sides of 18 KiB (budget 12664 MiB of 14766 MiB available); --memory-limit SIZE or off changes it | ceiling 720458 session sides of 18 KiB (budget 12664 MiB of 14766 MiB available), peak live 128, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1460 probes, least available 14607 MiB, process grew 204 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 720416 session sides of 18 KiB (budget 12663 MiB of 14765 MiB available); --memory-limit SIZE or off changes it | ceiling 720416 session sides of 18 KiB (budget 12663 MiB of 14765 MiB available), peak live 510, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1481 probes, least available 14236 MiB, process grew 597 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 7.78, guest CPU busy 48.2%, steal 0.0%, passed True
- af_xdp throughput 64: load 8.75, guest CPU busy 86.1%, steal 0.1%, passed True
- af_xdp throughput 256: load 9.59, guest CPU busy 90.8%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
