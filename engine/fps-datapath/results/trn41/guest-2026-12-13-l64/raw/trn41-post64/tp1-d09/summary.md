# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 22.31 | n/a | 10.00 | n/a | 223.1% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 22.31 to 22.31 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 22.31 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 1438800, handoff_in 1438800, handoff_dropped 0, unowned 4, rx_only_frames 819766, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 3066064, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 214730, handoff_in 167853, handoff_dropped 0, unowned 0, rx_only_frames 115909, ring_high_water 320, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3105228, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 213566, handoff_in 142785, handoff_dropped 0, unowned 2, rx_only_frames 114383, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 3048061, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 180131, handoff_in 154128, handoff_dropped 0, unowned 0, rx_only_frames 109317, ring_high_water 277, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3035349, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 161859, handoff_in 157144, handoff_dropped 0, unowned 0, rx_only_frames 113361, ring_high_water 283, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 3346526, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 167853, handoff_in 246653, handoff_dropped 0, unowned 0, rx_only_frames 93150, ring_high_water 285, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2752014, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 189515, handoff_in 197978, handoff_dropped 0, unowned 0, rx_only_frames 113403, ring_high_water 278, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3105450, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 146790, handoff_in 241863, handoff_dropped 0, unowned 0, rx_only_frames 68315, ring_high_water 326, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 3454092, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 164356, handoff_in 130396, handoff_dropped 0, unowned 2, rx_only_frames 91928, ring_high_water 286, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 7901447, handoff_in 7901447, handoff_dropped 0, unowned 4, rx_only_frames 4523212, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 818, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5091750, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 997946, handoff_in 976828, handoff_dropped 0, unowned 0, rx_only_frames 520227, ring_high_water 641, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5007826, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1027397, handoff_in 931445, handoff_dropped 0, unowned 2, rx_only_frames 541914, ring_high_water 811, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5106977, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 958242, handoff_in 1030423, handoff_dropped 0, unowned 0, rx_only_frames 572590, ring_high_water 818, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5176737, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 984114, handoff_in 1006656, handoff_dropped 0, unowned 0, rx_only_frames 567204, ring_high_water 692, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5065272, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1047790, handoff_in 996399, handoff_dropped 0, unowned 0, rx_only_frames 635977, ring_high_water 597, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5159379, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 941574, handoff_in 1020108, handoff_dropped 0, unowned 0, rx_only_frames 574692, ring_high_water 582, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5043152, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 928440, handoff_in 1024686, handoff_dropped 0, unowned 0, rx_only_frames 546388, ring_high_water 600, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5093022, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1015944, handoff_in 914902, handoff_dropped 0, unowned 2, rx_only_frames 564220, ring_high_water 791, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 7414672, handoff_in 7414672, handoff_dropped 0, unowned 4, rx_only_frames 4171349, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 844, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5082704, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 933550, handoff_in 911029, handoff_dropped 0, unowned 0, rx_only_frames 483776, ring_high_water 678, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5093746, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 982019, handoff_in 935487, handoff_dropped 0, unowned 2, rx_only_frames 535977, ring_high_water 665, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5257928, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 920336, handoff_in 959281, handoff_dropped 0, unowned 0, rx_only_frames 550038, ring_high_water 548, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5167974, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 906013, handoff_in 892395, handoff_dropped 0, unowned 0, rx_only_frames 496200, ring_high_water 474, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5104697, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 960229, handoff_in 896726, handoff_dropped 0, unowned 0, rx_only_frames 543551, ring_high_water 844, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5141849, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 936159, handoff_in 965160, handoff_dropped 0, unowned 0, rx_only_frames 567675, ring_high_water 568, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5159457, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 854031, handoff_in 958391, handoff_dropped 0, unowned 0, rx_only_frames 454902, ring_high_water 624, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5159547, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 922335, handoff_in 896203, handoff_dropped 0, unowned 2, rx_only_frames 539230, ring_high_water 503, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 722390 session sides of 18 KiB (budget 12698 MiB of 14804 MiB available); --memory-limit SIZE or off changes it | ceiling 722390 session sides of 18 KiB (budget 12698 MiB of 14804 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1478 probes, least available 14670 MiB, process grew 114 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 720491 session sides of 18 KiB (budget 12664 MiB of 14766 MiB available); --memory-limit SIZE or off changes it | ceiling 720491 session sides of 18 KiB (budget 12664 MiB of 14766 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1459 probes, least available 14619 MiB, process grew 204 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 721486 session sides of 18 KiB (budget 12682 MiB of 14786 MiB available); --memory-limit SIZE or off changes it | ceiling 721486 session sides of 18 KiB (budget 12682 MiB of 14786 MiB available), peak live 511, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1468 probes, least available 14224 MiB, process grew 611 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 2.5, guest CPU busy 48.9%, steal 0.1%, passed True
- af_xdp throughput 64: load 4.17, guest CPU busy 85.9%, steal 0.1%, passed True
- af_xdp throughput 256: load 5.35, guest CPU busy 91.6%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
