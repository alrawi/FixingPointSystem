# QA-06 benchmark summary

Host: x86_64, model removed, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

Agent of the af_xdp arm: x86_64 static musl, allocator jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms.

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures; concurrency: it must also be held, see below). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|

## Hold runs at the compared session rate level

Each backend runs its compared session rate level in every planned hold run (three of 120 s and one of 600 s with the preset trn31) and stops a level at its first run that is not held. A run is not held when the server side completed below 90% of the offered rate in three seconds in a row of the steady phase (read from the snapshot files), or on AF_XDP when a stack second line counts a SYN dropped at a full backlog. The runner then steps down the measured levels.

- af_xdp: **held 100,000 sessions/s** in 1 run(s) (120 s; achieved 100,040 over its steady seconds), after 1 level(s) tried.

| Backend | Level | Attempt | Run | Seconds | Achieved | Failed ratio | Seconds below 90% | Longest row | Hub resets at a full queue | SYNs dropped at a full backlog | Sessions handed over | Offers at a full queue | Started of planned | Held |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| af_xdp | 100,000 | 1 | 1 | 120 | 100,040 | 0.0 | 0 | 0 | 0 | 0 | 12,229,675 | 0 | 100.0% | yes |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 100000 steady | 12,250,000 | 100.0% | no |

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

- session_rate 100000 (steady), all lanes: handoff_out 104463209, handoff_in 104463209, handoff_dropped 0, unowned 3737, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 (steady) by lane: lane 0: tcp_frames 6957280, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6530576, handoff_in 6522620, handoff_dropped 0, unowned 480, rx_only_frames 0, ring_high_water 44, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 6960903, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6529918, handoff_in 6525575, handoff_dropped 0, unowned 196, rx_only_frames 0, ring_high_water 47, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 6977224, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6528984, handoff_in 6540703, handoff_dropped 0, unowned 116, rx_only_frames 0, ring_high_water 52, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 6970351, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6528512, handoff_in 6534460, handoff_dropped 0, unowned 32, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 6967074, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6527013, handoff_in 6531316, handoff_dropped 0, unowned 48, rx_only_frames 0, ring_high_water 45, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 6959028, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6527600, handoff_in 6524475, handoff_dropped 0, unowned 162, rx_only_frames 0, ring_high_water 55, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 6965509, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6528153, handoff_in 6530439, handoff_dropped 0, unowned 76, rx_only_frames 0, ring_high_water 56, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 6969915, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6527104, handoff_in 6533963, handoff_dropped 0, unowned 526, rx_only_frames 0, ring_high_water 71, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 6957147, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6531473, handoff_in 6522596, handoff_dropped 0, unowned 161, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 6973824, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6529502, handoff_in 6537786, handoff_dropped 0, unowned 160, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 6962187, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6530403, handoff_in 6526675, handoff_dropped 0, unowned 58, rx_only_frames 0, ring_high_water 49, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 6962682, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6529789, handoff_in 6527329, handoff_dropped 0, unowned 1336, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 6971256, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6527550, handoff_in 6535323, handoff_dropped 0, unowned 112, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 6959780, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6529307, handoff_in 6524957, handoff_dropped 0, unowned 58, rx_only_frames 0, ring_high_water 46, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 6956422, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6528559, handoff_in 6521975, handoff_dropped 0, unowned 26, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 6958089, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6528766, handoff_in 6523017, handoff_dropped 0, unowned 190, rx_only_frames 0, ring_high_water 37, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 100000 steady: both: ceiling 6273656 session sides of 18 KiB (budget 110279 MiB of 126325 MiB available); --memory-limit SIZE or off changes it | ceiling 6273656 session sides of 18 KiB (budget 110279 MiB of 126325 MiB available), peak live 466, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12244 probes, least available 126317 MiB, process grew 122 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 100000 steady | 466 | 126,325 | 126,317 | 17.6 | 0 | no |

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

- af_xdp session_rate 100000 steady: load 23.21, guest CPU busy 82.4%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
