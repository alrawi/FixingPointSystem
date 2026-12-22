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

- af_xdp 186,340: **returned**, 44 seconds checked, seconds below 90% at none s after the step, least share 99.4%, hub resets at a full queue 0, SYNs dropped at a full backlog 0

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

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 186340 (overload), all lanes: handoff_out 149694924, handoff_in 149694924, handoff_dropped 0, unowned 1027, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 186340 (overload) by lane: lane 0: tcp_frames 9982939, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9357373, handoff_in 9359414, handoff_dropped 0, unowned 370, rx_only_frames 0, ring_high_water 91, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 9973293, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9357082, handoff_in 9349694, handoff_dropped 0, unowned 19, rx_only_frames 0, ring_high_water 84, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 9984503, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9356180, handoff_in 9360091, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 75, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 9989100, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9356020, handoff_in 9364509, handoff_dropped 0, unowned 26, rx_only_frames 0, ring_high_water 88, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 9980640, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9353472, handoff_in 9356405, handoff_dropped 0, unowned 26, rx_only_frames 0, ring_high_water 83, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 9980644, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9354396, handoff_in 9357375, handoff_dropped 0, unowned 51, rx_only_frames 0, ring_high_water 89, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 9985968, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9354087, handoff_in 9362257, handoff_dropped 0, unowned 66, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 9977972, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9353654, handoff_in 9353908, handoff_dropped 0, unowned 96, rx_only_frames 0, ring_high_water 101, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 9978445, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9358642, handoff_in 9355269, handoff_dropped 0, unowned 51, rx_only_frames 0, ring_high_water 187, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 9981388, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9357414, handoff_in 9357123, handoff_dropped 0, unowned 60, rx_only_frames 0, ring_high_water 82, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 9985438, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9357456, handoff_in 9360854, handoff_dropped 0, unowned 26, rx_only_frames 0, ring_high_water 174, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 9966605, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9358677, handoff_in 9343476, handoff_dropped 0, unowned 48, rx_only_frames 0, ring_high_water 88, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 9983584, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9354452, handoff_in 9359160, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 9981166, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9355043, handoff_in 9357744, handoff_dropped 0, unowned 60, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 9978543, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9355637, handoff_in 9355336, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 203, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 9965722, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9355339, handoff_in 9342309, handoff_dropped 0, unowned 36, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 186340 overload: both: ceiling 6251220 session sides of 18 KiB (budget 109884 MiB of 125875 MiB available); --memory-limit SIZE or off changes it | ceiling 6251220 session sides of 18 KiB (budget 109884 MiB of 125875 MiB available), peak live 945, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 9486 probes, least available 125904 MiB, process grew 238 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 186340 overload | 945 | 125,875 | 125,904 | -31.4 | 0 | no |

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

- af_xdp session_rate 186340 overload: load 24.17, guest CPU busy 91.6%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
