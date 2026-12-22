# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures; concurrency: it must also be held, see below). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|

## Hold runs at the compared session rate level

Each backend runs its compared session rate level in every planned hold run (three of 120 s and one of 600 s with the preset trn31) and stops a level at its first run that is not held. A run is not held when the server side completed below 90% of the offered rate in three seconds in a row of the steady phase (read from the snapshot files), or on AF_XDP when a stack second line counts a SYN dropped at a full backlog. The runner then steps down the measured levels.

- af_xdp: **held 100,000 sessions/s** in 1 run(s) (600 s; achieved 100,007 over its steady seconds), after 1 level(s) tried.

| Backend | Level | Attempt | Run | Seconds | Achieved | Failed ratio | Seconds below 90% | Longest row | Hub resets at a full queue | SYNs dropped at a full backlog | Sessions handed over | Offers at a full queue | Started of planned | Held |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| af_xdp | 100,000 | 1 | 1 | 600 | 100,007 | 0.0 | 0 | 0 | 0 | 0 | 60,229,154 | 0 | 100.0% | yes |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 100000 steady | 60,250,000 | 100.0% | no |

No level is offer bound.

Targets quoted from:


The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 100000 (steady), all lanes: handoff_out 513980365, handoff_in 513980365, handoff_dropped 0, unowned 6645, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 (steady) by lane: lane 0: tcp_frames 34253846, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32129180, handoff_in 32114253, handoff_dropped 0, unowned 2194, rx_only_frames 0, ring_high_water 58, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 34256988, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32126390, handoff_in 32114875, handoff_dropped 0, unowned 236, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 34324602, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32122461, handoff_in 32178312, handoff_dropped 0, unowned 202, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 34273259, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32124633, handoff_in 32129763, handoff_dropped 0, unowned 222, rx_only_frames 0, ring_high_water 60, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 34280415, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32115521, handoff_in 32136890, handoff_dropped 0, unowned 182, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 34258198, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32119102, handoff_in 32118582, handoff_dropped 0, unowned 355, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 34271506, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32117639, handoff_in 32130849, handoff_dropped 0, unowned 444, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 34243974, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32116460, handoff_in 32102305, handoff_dropped 0, unowned 424, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 34210890, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32135575, handoff_in 32073788, handoff_dropped 0, unowned 426, rx_only_frames 0, ring_high_water 61, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 34289923, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32130634, handoff_in 32145123, handoff_dropped 0, unowned 354, rx_only_frames 0, ring_high_water 59, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 34265117, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32130041, handoff_in 32122269, handoff_dropped 0, unowned 232, rx_only_frames 0, ring_high_water 52, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 34302750, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32129107, handoff_in 32157750, handoff_dropped 0, unowned 352, rx_only_frames 0, ring_high_water 52, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 34230388, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32120098, handoff_in 32089452, handoff_dropped 0, unowned 140, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 34278520, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32120458, handoff_in 32137725, handoff_dropped 0, unowned 282, rx_only_frames 0, ring_high_water 51, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 34217009, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32125256, handoff_in 32080171, handoff_dropped 0, unowned 276, rx_only_frames 0, ring_high_water 66, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 34293185, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 32117810, handoff_in 32148258, handoff_dropped 0, unowned 324, rx_only_frames 0, ring_high_water 60, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 100000 steady: both: ceiling 6279467 session sides of 18 KiB (budget 110381 MiB of 126442 MiB available); --memory-limit SIZE or off changes it | ceiling 6279467 session sides of 18 KiB (budget 110381 MiB of 126442 MiB available), peak live 716, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 59267 probes, least available 126309 MiB, process grew 133 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 100000 steady | 716 | 126,442 | 126,309 | 190.2 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- No concurrency level with a guard figure, so no cost per side is measured.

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

- af_xdp session_rate 100000 steady: load 22.36, guest CPU busy 83.7%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
