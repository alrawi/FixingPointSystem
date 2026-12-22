# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | 484,000 (top of ladder) | n/a | 2,000,000 | n/a | 24.2% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 484,000 to 484,000 | 484,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 484,000 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 484000, all lanes: handoff_out 5526900, handoff_in 5526900, handoff_dropped 0, unowned 199, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 3720, drop_owner_age_max_us 0
  - concurrency 484000 by lane: lane 0: tcp_frames 364444, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345525, handoff_in 341623, handoff_dropped 0, unowned 50, rx_only_frames 0, ring_high_water 567, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 366569, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345178, handoff_in 343667, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 948, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 372951, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345042, handoff_in 349662, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 1490, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 366797, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345398, handoff_in 343859, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 880, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 366742, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345269, handoff_in 343704, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 1387, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 364509, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345748, handoff_in 341781, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 573, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 364857, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345535, handoff_in 341995, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 525, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 366215, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345324, handoff_in 343290, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 2019, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 367982, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345482, handoff_in 344944, handoff_dropped 0, unowned 15, rx_only_frames 0, ring_high_water 2418, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 369577, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345329, handoff_in 346467, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 3720, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 367756, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345817, handoff_in 344837, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 3096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 377892, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344912, handoff_in 354246, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 2781, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 368977, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345689, handoff_in 345988, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 1584, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 374133, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345173, handoff_in 350643, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 1680, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 365776, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345869, handoff_in 343013, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 3565, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 370300, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345610, handoff_in 347181, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 943, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 484000: both: ceiling 6274730 session sides of 18 KiB (budget 110298 MiB of 126347 MiB available); --memory-limit SIZE or off changes it | ceiling 6274730 session sides of 18 KiB (budget 110298 MiB of 126347 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1661 probes, least available 111811 MiB, process grew 14581 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 484000 | 968,000 | 126,347 | 111,811 | 15.4 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 15.4 KiB per side (concurrency 484000, 968,000 live sides) they hold 59 GiB, and the guard at its default needs about 67 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 484000: load 18.35, guest CPU busy 26.7%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
