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

- af_xdp 186,340: **returned**, 44 seconds checked, seconds below 90% at none s after the step, least share 99.5%, hub resets at a full queue 0, SYNs dropped at a full backlog 0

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

- session_rate 186340 (overload), all lanes: handoff_out 149775646, handoff_in 149775646, handoff_dropped 0, unowned 1013, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 186340 (overload) by lane: lane 0: tcp_frames 9987855, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9362300, handoff_in 9363974, handoff_dropped 0, unowned 324, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 9977380, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9362254, handoff_in 9353445, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 9988289, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9361672, handoff_in 9363618, handoff_dropped 0, unowned 46, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 9992085, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9361210, handoff_in 9367138, handoff_dropped 0, unowned 28, rx_only_frames 0, ring_high_water 84, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 9983499, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9358671, handoff_in 9359183, handoff_dropped 0, unowned 34, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 9985413, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9359482, handoff_in 9361829, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 9991817, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9359074, handoff_in 9367626, handoff_dropped 0, unowned 94, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 9984272, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9358877, handoff_in 9359774, handoff_dropped 0, unowned 58, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 9988163, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9363420, handoff_in 9364289, handoff_dropped 0, unowned 75, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 9986794, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9362544, handoff_in 9362095, handoff_dropped 0, unowned 70, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 9994069, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9362300, handoff_in 9369011, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 78, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 9972622, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9363609, handoff_in 9349121, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 9987798, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9359423, handoff_in 9363070, handoff_dropped 0, unowned 46, rx_only_frames 0, ring_high_water 84, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 9985590, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9360170, handoff_in 9361818, handoff_dropped 0, unowned 32, rx_only_frames 0, ring_high_water 96, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 9986416, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9360522, handoff_in 9362616, handoff_dropped 0, unowned 42, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 9970794, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9360118, handoff_in 9347039, handoff_dropped 0, unowned 32, rx_only_frames 0, ring_high_water 93, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 186340 overload: both: ceiling 6279733 session sides of 18 KiB (budget 110385 MiB of 126447 MiB available); --memory-limit SIZE or off changes it | ceiling 6279733 session sides of 18 KiB (budget 110385 MiB of 126447 MiB available), peak live 1859, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 9484 probes, least available 126310 MiB, process grew 209 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 186340 overload | 1,859 | 126,447 | 126,310 | 75.5 | 0 | no |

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

- af_xdp session_rate 186340 overload: load 27.69, guest CPU busy 87.8%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
