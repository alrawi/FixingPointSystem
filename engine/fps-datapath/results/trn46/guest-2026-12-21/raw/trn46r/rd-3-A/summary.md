# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|

## Overload step

The level for 30 s, 1.25 times the level for 2 s, and the level for 60 s more, as phases of the plan. The run returns when every second from 15 s after the end of the step to the end of the load completes at least 90% of the level on the server side, and no guard refuses a session.

- af_xdp 186,340: **DID NOT RETURN**, 44 seconds checked, seconds below 90% at 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58 s after the step, least share 44.5%, hub resets at a full queue 2,648,682, SYNs dropped at a full backlog 31,898,390

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 186340 overload | 17,702,300 | 100.0% | no |

No level is offer bound.

Targets quoted from:


The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|

## Failed sessions

- **af_xdp session_rate 186340 failed by connect_timeout**: 2963781 of 17708473 sessions (16.7%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 186340 overload: {'unexpected_reset': 2648363}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 186340 (overload), all lanes: handoff_out 149994862, handoff_in 149994862, handoff_dropped 614, unowned 1042, rx_only_frames 0, dropped_owner_idle 387, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 9624
  - session_rate 186340 (overload) by lane: lane 0: tcp_frames 10106717, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9369760, handoff_in 9473767, handoff_dropped 53, unowned 366, rx_only_frames 0, ring_high_water 3907, dropped_owner_idle 53, drop_owner_age_max_us 9528, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 10130443, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9369138, handoff_in 9494533, handoff_dropped 78, unowned 6, rx_only_frames 0, ring_high_water 2754, dropped_owner_idle 33, drop_owner_age_max_us 9526, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 10058782, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9372979, handoff_in 9428230, handoff_dropped 36, unowned 20, rx_only_frames 0, ring_high_water 2305, dropped_owner_idle 18, drop_owner_age_max_us 9535, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 10071130, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9372793, handoff_in 9440031, handoff_dropped 25, unowned 38, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 7, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 9989659, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9374768, handoff_in 9362976, handoff_dropped 28, unowned 22, rx_only_frames 0, ring_high_water 3031, dropped_owner_idle 26, drop_owner_age_max_us 9614, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 9998095, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9373044, handoff_in 9372544, handoff_dropped 32, unowned 71, rx_only_frames 0, ring_high_water 2995, dropped_owner_idle 32, drop_owner_age_max_us 9617, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 10069287, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9366071, handoff_in 9438797, handoff_dropped 16, unowned 74, rx_only_frames 0, ring_high_water 3032, dropped_owner_idle 16, drop_owner_age_max_us 9606, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 9981786, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9372313, handoff_in 9355009, handoff_dropped 55, unowned 80, rx_only_frames 0, ring_high_water 3861, dropped_owner_idle 27, drop_owner_age_max_us 9606, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 9985642, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9375434, handoff_in 9359988, handoff_dropped 9, unowned 69, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 52, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 10044348, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9375517, handoff_in 9413992, handoff_dropped 82, unowned 66, rx_only_frames 0, ring_high_water 2874, dropped_owner_idle 37, drop_owner_age_max_us 9606, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 9946722, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9378516, handoff_in 9323313, handoff_dropped 46, unowned 36, rx_only_frames 0, ring_high_water 3322, dropped_owner_idle 30, drop_owner_age_max_us 9620, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 9845818, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9387092, handoff_in 9228003, handoff_dropped 45, unowned 26, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 25, drop_owner_age_max_us 9607, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 9946093, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9377058, handoff_in 9321814, handoff_dropped 14, unowned 22, rx_only_frames 0, ring_high_water 3427, dropped_owner_idle 0, drop_owner_age_max_us 81, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 9927232, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9380104, handoff_in 9305683, handoff_dropped 27, unowned 54, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 22, drop_owner_age_max_us 9624, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 9982657, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9373328, handoff_in 9357832, handoff_dropped 37, unowned 30, rx_only_frames 0, ring_high_water 3565, dropped_owner_idle 37, drop_owner_age_max_us 9600, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 9941017, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9376947, handoff_in 9318350, handoff_dropped 31, unowned 62, rx_only_frames 0, ring_high_water 2314, dropped_owner_idle 31, drop_owner_age_max_us 9613, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 186340 overload: both: ceiling 6279510 session sides of 18 KiB (budget 110382 MiB of 126443 MiB available); --memory-limit SIZE or off changes it | ceiling 6279510 session sides of 18 KiB (budget 110382 MiB of 126443 MiB available), peak live 501212, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 9810 probes, least available 106070 MiB, process grew 20263 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 186340 overload | 501,212 | 126,443 | 106,070 | 41.6 | 0 | no |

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

- af_xdp session_rate 186340 overload: load 22.37, guest CPU busy 81.4%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
