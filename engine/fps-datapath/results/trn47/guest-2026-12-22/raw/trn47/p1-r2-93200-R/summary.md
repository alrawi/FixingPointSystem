# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 93,242 (top of ladder) | n/a | 100,000 | n/a | 93.2% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 93,242 to 93,242 | 93,200 | none | n/a | NO | YES |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 93200 | 5,825,000 | 100.0% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 93,242 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 93200, all lanes: handoff_out 49811426, handoff_in 49811426, handoff_dropped 0, unowned 797, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 93200 by lane: lane 0: tcp_frames 3310630, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3114491, handoff_in 3103813, handoff_dropped 0, unowned 230, rx_only_frames 0, ring_high_water 37, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 3322870, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3113295, handoff_in 3114993, handoff_dropped 0, unowned 20, rx_only_frames 0, ring_high_water 43, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 3325904, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3113125, handoff_in 3117839, handoff_dropped 0, unowned 34, rx_only_frames 0, ring_high_water 35, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 3323540, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3113112, handoff_in 3115677, handoff_dropped 0, unowned 62, rx_only_frames 0, ring_high_water 38, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 3323275, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3112505, handoff_in 3115419, handoff_dropped 0, unowned 22, rx_only_frames 0, ring_high_water 44, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 3323900, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3112590, handoff_in 3116228, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 45, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 3325382, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3112184, handoff_in 3117677, handoff_dropped 0, unowned 54, rx_only_frames 0, ring_high_water 48, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 3328071, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3112045, handoff_in 3119939, handoff_dropped 0, unowned 60, rx_only_frames 0, ring_high_water 41, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 3307655, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3114699, handoff_in 3101013, handoff_dropped 0, unowned 45, rx_only_frames 0, ring_high_water 49, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 3327918, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3113448, handoff_in 3119801, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 3312796, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3114231, handoff_in 3105645, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 41, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 3320220, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3113570, handoff_in 3112539, handoff_dropped 0, unowned 30, rx_only_frames 0, ring_high_water 36, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 3324268, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3112690, handoff_in 3116385, handoff_dropped 0, unowned 28, rx_only_frames 0, ring_high_water 33, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 3317367, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3113202, handoff_in 3110142, handoff_dropped 0, unowned 36, rx_only_frames 0, ring_high_water 33, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 3318064, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3113545, handoff_in 3110778, handoff_dropped 0, unowned 32, rx_only_frames 0, ring_high_water 49, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 3321236, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 3112694, handoff_in 3113538, handoff_dropped 0, unowned 36, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 93200: both: ceiling 6278440 session sides of 18 KiB (budget 110363 MiB of 126421 MiB available); --memory-limit SIZE or off changes it | ceiling 6278440 session sides of 18 KiB (budget 110363 MiB of 126421 MiB available), peak live 399, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6384 probes, least available 126390 MiB, process grew 115 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 93200 | 399 | 126,421 | 126,390 | 79.6 | 0 | no |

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

- af_xdp session_rate 93200: load 23.48, guest CPU busy 79.6%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
