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
| session_rate | not run | 170,665 |

## Failed sessions

- **af_xdp session_rate 204974 failed by connect_timeout**: 2302421 of 25110704 sessions (9.2%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 204974: {'unexpected_reset': 1663043}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 204974, all lanes: handoff_out 210942973, handoff_in 210942973, handoff_dropped 464, unowned 4341, rx_only_frames 0, dropped_owner_idle 464, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 8905
  - session_rate 204974 by lane: lane 0: tcp_frames 14114579, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13182687, handoff_in 13231192, handoff_dropped 13, unowned 462, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 13, drop_owner_age_max_us 8480, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 14162054, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13177720, handoff_in 13275324, handoff_dropped 0, unowned 130, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 14038586, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13189309, handoff_in 13159221, handoff_dropped 272, unowned 142, rx_only_frames 0, ring_high_water 1902, dropped_owner_idle 272, drop_owner_age_max_us 8633, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 14029952, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13186549, handoff_in 13150973, handoff_dropped 19, unowned 12, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 19, drop_owner_age_max_us 8482, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 14134944, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13177234, handoff_in 13249064, handoff_dropped 0, unowned 220, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 14094397, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13179106, handoff_in 13213224, handoff_dropped 5, unowned 167, rx_only_frames 0, ring_high_water 2992, dropped_owner_idle 5, drop_owner_age_max_us 8479, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 14116259, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13178071, handoff_in 13233962, handoff_dropped 0, unowned 110, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 14202397, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13171499, handoff_in 13311954, handoff_dropped 8, unowned 664, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 8, drop_owner_age_max_us 8689, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 14001998, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13191450, handoff_in 13126023, handoff_dropped 136, unowned 116, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 136, drop_owner_age_max_us 8905, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 14043341, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13188553, handoff_in 13163448, handoff_dropped 0, unowned 136, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 14034075, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13186698, handoff_in 13155173, handoff_dropped 0, unowned 116, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 13965963, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13192299, handoff_in 13092124, handoff_dropped 0, unowned 1872, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 14004625, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13187275, handoff_in 13127114, handoff_dropped 11, unowned 22, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 11, drop_owner_age_max_us 8480, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 14017338, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13189419, handoff_in 13140682, handoff_dropped 0, unowned 70, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 14045203, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13181865, handoff_in 13167223, handoff_dropped 0, unowned 34, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 14023640, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13183239, handoff_in 13146272, handoff_dropped 0, unowned 68, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 204974: both: ceiling 6283822 session sides of 18 KiB (budget 110457 MiB of 126530 MiB available); --memory-limit SIZE or off changes it | ceiling 6283822 session sides of 18 KiB (budget 110457 MiB of 126530 MiB available), peak live 614389, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12612 probes, least available 105494 MiB, process grew 20836 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 204974 | 614,389 | 126,530 | 105,494 | 35.1 | 0 | no |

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

- af_xdp session_rate 204974: load 21.39, guest CPU busy 84.7%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
