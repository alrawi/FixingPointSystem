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

- af_xdp 186,340: **DID NOT RETURN**, 44 seconds checked, seconds below 90% at 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58 s after the step, least share 44.5%, hub resets at a full queue 3,285,982, SYNs dropped at a full backlog 39,801,302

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

- **af_xdp session_rate 186340 failed by connect_timeout**: 3774704 of 17708473 sessions (21.3%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 186340 overload: {'unexpected_reset': 3285630}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 186340 (overload), all lanes: handoff_out 149080367, handoff_in 149080367, handoff_dropped 372, unowned 1086, rx_only_frames 0, dropped_owner_idle 288, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 11674
  - session_rate 186340 (overload) by lane: lane 0: tcp_frames 10167132, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9307951, handoff_in 9530608, handoff_dropped 10, unowned 386, rx_only_frames 0, ring_high_water 3799, dropped_owner_idle 6, drop_owner_age_max_us 11570, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 9975531, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9315752, handoff_in 9349371, handoff_dropped 11, unowned 34, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 11, drop_owner_age_max_us 11622, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 9914657, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9320285, handoff_in 9292552, handoff_dropped 20, unowned 20, rx_only_frames 0, ring_high_water 2010, dropped_owner_idle 13, drop_owner_age_max_us 11574, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 10048280, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9314253, handoff_in 9418378, handoff_dropped 19, unowned 18, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 19, drop_owner_age_max_us 11572, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 10010079, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9313078, handoff_in 9381253, handoff_dropped 39, unowned 30, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 26, drop_owner_age_max_us 11571, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 10022492, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9311103, handoff_in 9394865, handoff_dropped 24, unowned 45, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 24, drop_owner_age_max_us 11674, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 10021972, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9312942, handoff_in 9394326, handoff_dropped 13, unowned 96, rx_only_frames 0, ring_high_water 3352, dropped_owner_idle 9, drop_owner_age_max_us 11555, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 10094990, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9304173, handoff_in 9462223, handoff_dropped 17, unowned 56, rx_only_frames 0, ring_high_water 3677, dropped_owner_idle 11, drop_owner_age_max_us 11568, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 9884175, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9322738, handoff_in 9264555, handoff_dropped 16, unowned 65, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 31, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 9780009, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9327357, handoff_in 9166846, handoff_dropped 21, unowned 42, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 21, drop_owner_age_max_us 11565, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 9885005, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9319395, handoff_in 9264422, handoff_dropped 43, unowned 58, rx_only_frames 0, ring_high_water 2673, dropped_owner_idle 42, drop_owner_age_max_us 11597, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 9818181, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9324117, handoff_in 9202656, handoff_dropped 23, unowned 52, rx_only_frames 0, ring_high_water 2888, dropped_owner_idle 11, drop_owner_age_max_us 11555, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 9965250, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9316382, handoff_in 9340100, handoff_dropped 43, unowned 50, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 43, drop_owner_age_max_us 11597, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 9744407, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9328943, handoff_in 9134547, handoff_dropped 21, unowned 42, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 15, drop_owner_age_max_us 11652, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 9926347, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9318211, handoff_in 9304991, handoff_dropped 23, unowned 48, rx_only_frames 0, ring_high_water 3894, dropped_owner_idle 15, drop_owner_age_max_us 11562, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 9793120, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9323687, handoff_in 9178674, handoff_dropped 29, unowned 44, rx_only_frames 0, ring_high_water 2401, dropped_owner_idle 22, drop_owner_age_max_us 11568, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 186340 overload: both: ceiling 6279012 session sides of 18 KiB (budget 110373 MiB of 126433 MiB available); --memory-limit SIZE or off changes it | ceiling 6279012 session sides of 18 KiB (budget 110373 MiB of 126433 MiB available), peak live 558532, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 9828 probes, least available 104478 MiB, process grew 21878 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 186340 overload | 558,532 | 126,433 | 104,478 | 40.3 | 0 | no |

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

- af_xdp session_rate 186340 overload: load 20.83, guest CPU busy 81.1%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
