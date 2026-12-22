# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 4,969 (top of ladder) | n/a | 100,000 | n/a | 5.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 4,969 to 4,969 | 5,000 | none | n/a | NO | YES |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 5000 | 312,500 | 99.5% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 4,969 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 5000, all lanes: handoff_out 2828790, handoff_in 2828790, handoff_dropped 0, unowned 689, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 9, drop_owner_age_max_us 0
  - session_rate 5000 by lane: lane 0: tcp_frames 188321, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176917, handoff_in 176509, handoff_dropped 0, unowned 234, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 188597, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176833, handoff_in 176860, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 7, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 188066, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176930, handoff_in 176188, handoff_dropped 0, unowned 38, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 191076, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176563, handoff_in 179039, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 186659, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176696, handoff_in 174974, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 7, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 189606, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176270, handoff_in 177818, handoff_dropped 0, unowned 39, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 189667, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176617, handoff_in 177845, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 190166, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176380, handoff_in 178296, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 186755, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 177325, handoff_in 175070, handoff_dropped 0, unowned 60, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 187321, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176993, handoff_in 175532, handoff_dropped 0, unowned 48, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 188520, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 177239, handoff_in 176680, handoff_dropped 0, unowned 22, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 188949, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 177070, handoff_in 177152, handoff_dropped 0, unowned 20, rx_only_frames 0, ring_high_water 7, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 190219, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176616, handoff_in 178315, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 188421, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176713, handoff_in 176586, handoff_dropped 0, unowned 34, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 189221, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176872, handoff_in 177383, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 186262, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 176756, handoff_in 174543, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 5000: both: ceiling 6278889 session sides of 18 KiB (budget 110371 MiB of 126430 MiB available); --memory-limit SIZE or off changes it | ceiling 6278889 session sides of 18 KiB (budget 110371 MiB of 126430 MiB available), peak live 31, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6451 probes, least available 126423 MiB, process grew 49 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 5000 | 31 | 126,430 | 126,423 | 231.2 | 0 | no |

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

- af_xdp session_rate 5000: load 5.66, guest CPU busy 17.5%, steal 0.1%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
