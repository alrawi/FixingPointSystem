# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 62,098 (top of ladder) | n/a | 100,000 | n/a | 62.1% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 62,098 to 62,098 | 62,100 | none | n/a | NO | YES |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 62100 | 3,881,250 | 100.0% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 62,098 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 62100, all lanes: handoff_out 33360532, handoff_in 33360532, handoff_dropped 0, unowned 2089, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 62100 by lane: lane 0: tcp_frames 2220594, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2086009, handoff_in 2081856, handoff_dropped 0, unowned 286, rx_only_frames 0, ring_high_water 25, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 2225145, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084938, handoff_in 2086023, handoff_dropped 0, unowned 26, rx_only_frames 0, ring_high_water 26, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2224009, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2085068, handoff_in 2084796, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 29, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 2233986, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084584, handoff_in 2094283, handoff_dropped 0, unowned 98, rx_only_frames 0, ring_high_water 29, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2222590, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084732, handoff_in 2083544, handoff_dropped 0, unowned 110, rx_only_frames 0, ring_high_water 26, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2227184, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084791, handoff_in 2088191, handoff_dropped 0, unowned 36, rx_only_frames 0, ring_high_water 23, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 2229489, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084549, handoff_in 2090247, handoff_dropped 0, unowned 50, rx_only_frames 0, ring_high_water 21, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2229473, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084163, handoff_in 2090183, handoff_dropped 0, unowned 287, rx_only_frames 0, ring_high_water 24, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 2208902, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2086828, handoff_in 2071004, handoff_dropped 0, unowned 139, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 2230660, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084898, handoff_in 2091109, handoff_dropped 0, unowned 104, rx_only_frames 0, ring_high_water 26, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 2219672, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2085645, handoff_in 2080850, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 24, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 2223420, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2085504, handoff_in 2084416, handoff_dropped 0, unowned 728, rx_only_frames 0, ring_high_water 28, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 2227998, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084519, handoff_in 2088722, handoff_dropped 0, unowned 96, rx_only_frames 0, ring_high_water 26, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 2219892, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084549, handoff_in 2081121, handoff_dropped 0, unowned 28, rx_only_frames 0, ring_high_water 22, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 2223015, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2085104, handoff_in 2084143, handoff_dropped 0, unowned 30, rx_only_frames 0, ring_high_water 23, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 2218752, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2084651, handoff_in 2080044, handoff_dropped 0, unowned 29, rx_only_frames 0, ring_high_water 21, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 62100: both: ceiling 6281761 session sides of 18 KiB (budget 110421 MiB of 126488 MiB available); --memory-limit SIZE or off changes it | ceiling 6281761 session sides of 18 KiB (budget 110421 MiB of 126488 MiB available), peak live 233, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6416 probes, least available 126472 MiB, process grew 97 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 62100 | 233 | 126,488 | 126,472 | 70.3 | 0 | no |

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

- af_xdp session_rate 62100: load 18.52, guest CPU busy 71.5%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
