# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | 1,000,000 (top of ladder) | n/a | 2,000,000 | n/a | 50.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 1,000,000 to 1,000,000 | 1,000,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 1,000,000 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 1e+06, all lanes: handoff_out 12598217, handoff_in 12598217, handoff_dropped 103408, unowned 229, rx_only_frames 0, dropped_owner_idle 97970, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 46299
  - concurrency 1e+06 by lane: lane 0: tcp_frames 848967, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 790734, handoff_in 796011, handoff_dropped 5835, unowned 72, rx_only_frames 0, ring_high_water 4065, dropped_owner_idle 5425, drop_owner_age_max_us 44506, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 839401, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 792064, handoff_in 787544, handoff_dropped 5585, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 5307, drop_owner_age_max_us 46299, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 814452, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 791239, handoff_in 763480, handoff_dropped 8406, unowned 4, rx_only_frames 0, ring_high_water 3931, dropped_owner_idle 8189, drop_owner_age_max_us 44991, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 858103, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 788766, handoff_in 805034, handoff_dropped 8158, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 7906, drop_owner_age_max_us 45363, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 842200, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 791834, handoff_in 789331, handoff_dropped 7384, unowned 0, rx_only_frames 0, ring_high_water 2666, dropped_owner_idle 6763, drop_owner_age_max_us 44210, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 824645, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 792917, handoff_in 773151, handoff_dropped 4735, unowned 15, rx_only_frames 0, ring_high_water 3614, dropped_owner_idle 4506, drop_owner_age_max_us 44715, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 833912, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 791435, handoff_in 781721, handoff_dropped 8344, unowned 22, rx_only_frames 0, ring_high_water 3537, dropped_owner_idle 7569, drop_owner_age_max_us 44594, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 830058, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 790027, handoff_in 777970, handoff_dropped 6123, unowned 18, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 5606, drop_owner_age_max_us 45089, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 859350, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 783611, handoff_in 806581, handoff_dropped 9188, unowned 12, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 9071, drop_owner_age_max_us 42629, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 828770, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 787367, handoff_in 776655, handoff_dropped 5995, unowned 12, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 5512, drop_owner_age_max_us 44379, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 845382, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 782510, handoff_in 793239, handoff_dropped 7034, unowned 4, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 7034, drop_owner_age_max_us 45467, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 861968, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 778718, handoff_in 808713, handoff_dropped 3217, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 3095, drop_owner_age_max_us 42765, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 840722, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 786641, handoff_in 788967, handoff_dropped 7339, unowned 16, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 6898, drop_owner_age_max_us 42606, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 845747, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 781079, handoff_in 793573, handoff_dropped 4337, unowned 10, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 4147, drop_owner_age_max_us 42725, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 839053, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 785481, handoff_in 786373, handoff_dropped 9440, unowned 4, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 8786, drop_owner_age_max_us 43160, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 820916, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 783794, handoff_in 769874, handoff_dropped 2288, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2156, drop_owner_age_max_us 46274, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 1e+06: both: ceiling 6214841 session sides of 18 KiB (budget 109245 MiB of 125144 MiB available); --memory-limit SIZE or off changes it | ceiling 6214841 session sides of 18 KiB (budget 109245 MiB of 125144 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2287 probes, least available 95703 MiB, process grew 30578 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 1e+06 | 2,000,000 | 125,144 | 95,703 | 15.1 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 15.1 KiB per side (concurrency 1e+06, 2,000,000 live sides) they hold 58 GiB, and the guard at its default needs about 66 GiB available to admit them (budget 7/8 of available less 256 MiB).

## Sysctls of the client and the server namespace

- af_xdp fs.file-max: client 9223372036854775807 (same)
- af_xdp fs.nr_open: client 2147483584 (same)
- af_xdp net.core.rmem_max: client 4194304 (same)
- af_xdp net.core.somaxconn: client 4096 (same)
- af_xdp net.core.wmem_max: client 4194304 (same)
- af_xdp net.ipv4.ip_local_port_range: client 32768 60999 (same)
- af_xdp net.ipv4.tcp_congestion_control: client cubic (same)
- af_xdp net.ipv4.tcp_max_syn_backlog: client 4096 (same)
- af_xdp net.ipv4.tcp_max_tw_buckets: client 262144 (same)
- af_xdp net.ipv4.tcp_syncookies: client 1 (same)
- af_xdp net.ipv4.tcp_tw_reuse: client 2 (same)

## Ports and bound XDP mode

- af_xdp, client port `enp8s0np0`: driver ice, MTU 1500, channels combined 16 of 16
- af_xdp, server port `enp9s0np1`: driver ice, MTU 1500, channels combined 16 of 16
  - agent bound port client0 on `enp8s0np0`: attach native, queues 16 (16 zero copy), xdp_driver_mode XDP_MODE_ZERO_COPY
  - agent bound port server0 on `enp9s0np1`: attach native, queues 16 (16 zero copy), xdp_driver_mode XDP_MODE_ZERO_COPY

## Load of the host during the runs

- af_xdp concurrency 1e+06: load 9.59, guest CPU busy 35.3%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
