# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 23.37 | n/a | 10.00 | n/a | 233.7% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 23.37 to 23.37 | 64 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 23.37 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 4043515, handoff_in 4043515, handoff_dropped 0, unowned 4, rx_only_frames 2306767, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 361, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 3627929, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 531806, handoff_in 492345, handoff_dropped 0, unowned 0, rx_only_frames 306849, ring_high_water 328, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3787999, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 530749, handoff_in 499028, handoff_dropped 0, unowned 2, rx_only_frames 295406, ring_high_water 361, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 3748936, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 492535, handoff_in 521481, handoff_dropped 0, unowned 0, rx_only_frames 311975, ring_high_water 257, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3498496, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 486333, handoff_in 507552, handoff_dropped 0, unowned 0, rx_only_frames 263157, ring_high_water 343, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 3713503, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 503673, handoff_in 526551, handoff_dropped 0, unowned 0, rx_only_frames 282749, ring_high_water 238, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 3672120, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 526089, handoff_in 467681, handoff_dropped 0, unowned 0, rx_only_frames 302717, ring_high_water 321, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3290184, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 503984, handoff_in 540653, handoff_dropped 0, unowned 0, rx_only_frames 265183, ring_high_water 298, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 3540406, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 468346, handoff_in 488224, handoff_dropped 0, unowned 2, rx_only_frames 278731, ring_high_water 262, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 64, all lanes: handoff_out 8322274, handoff_in 8322274, handoff_dropped 0, unowned 4, rx_only_frames 4808104, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 703, drop_owner_age_max_us 0
  - throughput 64 by lane: lane 0: tcp_frames 5236110, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1068091, handoff_in 1009954, handoff_dropped 0, unowned 0, rx_only_frames 587659, ring_high_water 629, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 4938800, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1052919, handoff_in 1025420, handoff_dropped 0, unowned 2, rx_only_frames 558229, ring_high_water 703, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5095576, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1041265, handoff_in 1055030, handoff_dropped 0, unowned 0, rx_only_frames 630114, ring_high_water 567, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5327837, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1010286, handoff_in 1034828, handoff_dropped 0, unowned 0, rx_only_frames 577317, ring_high_water 512, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5293250, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1115029, handoff_in 1046084, handoff_dropped 0, unowned 0, rx_only_frames 677049, ring_high_water 618, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5181191, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1061033, handoff_in 1050592, handoff_dropped 0, unowned 0, rx_only_frames 644381, ring_high_water 523, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5395995, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 931229, handoff_in 1089080, handoff_dropped 0, unowned 0, rx_only_frames 554373, ring_high_water 581, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5280113, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1042422, handoff_in 1011286, handoff_dropped 0, unowned 2, rx_only_frames 578982, ring_high_water 573, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- throughput 256, all lanes: handoff_out 7925197, handoff_in 7925197, handoff_dropped 0, unowned 4, rx_only_frames 4522829, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 1069, drop_owner_age_max_us 0
  - throughput 256 by lane: lane 0: tcp_frames 5129872, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1000458, handoff_in 959820, handoff_dropped 0, unowned 0, rx_only_frames 555099, ring_high_water 568, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 5167239, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1085092, handoff_in 964847, handoff_dropped 0, unowned 2, rx_only_frames 598171, ring_high_water 645, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 5182989, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 957202, handoff_in 1022220, handoff_dropped 0, unowned 0, rx_only_frames 584651, ring_high_water 1069, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 5239616, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 956518, handoff_in 985115, handoff_dropped 0, unowned 0, rx_only_frames 535275, ring_high_water 537, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 5245588, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1005628, handoff_in 1051218, handoff_dropped 0, unowned 0, rx_only_frames 578230, ring_high_water 596, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 5182978, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1001543, handoff_in 982824, handoff_dropped 0, unowned 0, rx_only_frames 567157, ring_high_water 600, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 5178508, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 961782, handoff_in 990663, handoff_dropped 0, unowned 0, rx_only_frames 558758, ring_high_water 572, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 5211008, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 956974, handoff_in 968490, handoff_dropped 0, unowned 2, rx_only_frames 545488, ring_high_water 759, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp throughput 16: both: ceiling 724467 session sides of 18 KiB (budget 12734 MiB of 14846 MiB available); --memory-limit SIZE or off changes it | ceiling 724467 session sides of 18 KiB (budget 12734 MiB of 14846 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1475 probes, least available 14714 MiB, process grew 126 MiB at most, refusals waiting 0 at most
- af_xdp throughput 64: both: ceiling 723957 session sides of 18 KiB (budget 12725 MiB of 14836 MiB available); --memory-limit SIZE or off changes it | ceiling 723957 session sides of 18 KiB (budget 12725 MiB of 14836 MiB available), peak live 129, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1460 probes, least available 14672 MiB, process grew 226 MiB at most, refusals waiting 0 at most
- af_xdp throughput 256: both: ceiling 725516 session sides of 18 KiB (budget 12753 MiB of 14867 MiB available); --memory-limit SIZE or off changes it | ceiling 725516 session sides of 18 KiB (budget 12753 MiB of 14867 MiB available), peak live 510, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1467 probes, least available 14284 MiB, process grew 618 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 9.41, guest CPU busy 56.2%, steal 0.0%, passed True
- af_xdp throughput 64: load 9.46, guest CPU busy 86.8%, steal 0.0%, passed True
- af_xdp throughput 256: load 9.81, guest CPU busy 92.1%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
