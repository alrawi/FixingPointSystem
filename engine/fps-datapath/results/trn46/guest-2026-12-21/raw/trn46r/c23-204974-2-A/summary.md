# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | no level passed in every repeat | n/a | 100,000 | n/a | 0.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 0 to 0 | none | none | n/a | NO | no |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 204974 | 25,109,315 | 100.0% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 165,221 |

## Failed sessions

- **af_xdp session_rate 204974 failed by connect_timeout**: 2758570 of 25110704 sessions (11.0%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 204974: {'unexpected_reset': 1861023}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 204974, all lanes: handoff_out 210237961, handoff_in 210237961, handoff_dropped 358, unowned 1487, rx_only_frames 0, dropped_owner_idle 273, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 10859
  - session_rate 204974 by lane: lane 0: tcp_frames 14056545, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13140220, handoff_in 13176932, handoff_dropped 21, unowned 482, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 20, drop_owner_age_max_us 10856, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 14037698, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13137481, handoff_in 13158909, handoff_dropped 48, unowned 68, rx_only_frames 0, ring_high_water 2547, dropped_owner_idle 45, drop_owner_age_max_us 10859, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 14062651, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13138795, handoff_in 13182103, handoff_dropped 47, unowned 52, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 25, drop_owner_age_max_us 10844, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 14084545, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13137084, handoff_in 13201462, handoff_dropped 12, unowned 32, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 12, drop_owner_age_max_us 10849, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 14005732, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13136802, handoff_in 13128681, handoff_dropped 21, unowned 22, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 21, drop_owner_age_max_us 10814, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 13972639, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13140125, handoff_in 13098598, handoff_dropped 23, unowned 84, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 23, drop_owner_age_max_us 10830, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 14061440, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13132595, handoff_in 13181528, handoff_dropped 48, unowned 112, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 48, drop_owner_age_max_us 10831, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 14038339, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13130840, handoff_in 13159298, handoff_dropped 24, unowned 112, rx_only_frames 0, ring_high_water 3483, dropped_owner_idle 24, drop_owner_age_max_us 10777, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 14004412, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13144724, handoff_in 13128781, handoff_dropped 0, unowned 96, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 13966832, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13146548, handoff_in 13091561, handoff_dropped 15, unowned 66, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 15, drop_owner_age_max_us 10851, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 13942517, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13149545, handoff_in 13069058, handoff_dropped 13, unowned 32, rx_only_frames 0, ring_high_water 2674, dropped_owner_idle 13, drop_owner_age_max_us 10846, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 13906236, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13151825, handoff_in 13034803, handoff_dropped 8, unowned 96, rx_only_frames 0, ring_high_water 2342, dropped_owner_idle 8, drop_owner_age_max_us 10851, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 14023147, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13139348, handoff_in 13144835, handoff_dropped 0, unowned 55, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 14030557, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13139122, handoff_in 13152504, handoff_dropped 26, unowned 70, rx_only_frames 0, ring_high_water 2094, dropped_owner_idle 0, drop_owner_age_max_us 12, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 14100001, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13133199, handoff_in 13218127, handoff_dropped 19, unowned 36, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 19, drop_owner_age_max_us 10851, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 13987424, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13139708, handoff_in 13110781, handoff_dropped 33, unowned 72, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 14, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 204974: both: ceiling 6278380 session sides of 18 KiB (budget 110362 MiB of 126420 MiB available); --memory-limit SIZE or off changes it | ceiling 6278380 session sides of 18 KiB (budget 110362 MiB of 126420 MiB available), peak live 631974, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12606 probes, least available 104690 MiB, process grew 21606 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 204974 | 631,974 | 126,420 | 104,690 | 35.2 | 0 | no |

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

- af_xdp session_rate 204974: load 23.62, guest CPU busy 85.1%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
