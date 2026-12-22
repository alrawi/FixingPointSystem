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

- concurrency 484000, all lanes: handoff_out 5592916, handoff_in 5592916, handoff_dropped 3942, unowned 187, rx_only_frames 0, dropped_owner_idle 3454, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 18175
  - concurrency 484000 by lane: lane 0: tcp_frames 368868, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349569, handoff_in 345778, handoff_dropped 295, unowned 72, rx_only_frames 0, ring_high_water 1612, dropped_owner_idle 104, drop_owner_age_max_us 17128, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 370737, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349294, handoff_in 347563, handoff_dropped 42, unowned 0, rx_only_frames 0, ring_high_water 3252, dropped_owner_idle 0, drop_owner_age_max_us 56, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 369217, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349708, handoff_in 346159, handoff_dropped 20, unowned 2, rx_only_frames 0, ring_high_water 1550, dropped_owner_idle 20, drop_owner_age_max_us 16987, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 374974, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349219, handoff_in 351535, handoff_dropped 338, unowned 16, rx_only_frames 0, ring_high_water 2062, dropped_owner_idle 274, drop_owner_age_max_us 17467, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 384002, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 348634, handoff_in 359896, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 367064, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349993, handoff_in 344173, handoff_dropped 46, unowned 11, rx_only_frames 0, ring_high_water 1883, dropped_owner_idle 16, drop_owner_age_max_us 17190, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 376876, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349099, handoff_in 353213, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 365741, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349692, handoff_in 342846, handoff_dropped 136, unowned 8, rx_only_frames 0, ring_high_water 1503, dropped_owner_idle 136, drop_owner_age_max_us 17060, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 368620, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349773, handoff_in 345546, handoff_dropped 475, unowned 16, rx_only_frames 0, ring_high_water 2667, dropped_owner_idle 401, drop_owner_age_max_us 17136, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 368273, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349847, handoff_in 345247, handoff_dropped 422, unowned 16, rx_only_frames 0, ring_high_water 2606, dropped_owner_idle 362, drop_owner_age_max_us 16955, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 372394, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 350056, handoff_in 349165, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 2648, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 380714, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349169, handoff_in 356882, handoff_dropped 22, unowned 0, rx_only_frames 0, ring_high_water 3535, dropped_owner_idle 22, drop_owner_age_max_us 17028, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 380775, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349371, handoff_in 357041, handoff_dropped 390, unowned 6, rx_only_frames 0, ring_high_water 3656, dropped_owner_idle 390, drop_owner_age_max_us 16965, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 369285, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 350025, handoff_in 346104, handoff_dropped 112, unowned 8, rx_only_frames 0, ring_high_water 2725, dropped_owner_idle 112, drop_owner_age_max_us 16947, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 379646, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 349343, handoff_in 356087, handoff_dropped 922, unowned 4, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 922, drop_owner_age_max_us 18175, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 368694, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 350124, handoff_in 345681, handoff_dropped 722, unowned 10, rx_only_frames 0, ring_high_water 1984, dropped_owner_idle 695, drop_owner_age_max_us 16966, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 484000: both: ceiling 6217113 session sides of 18 KiB (budget 109285 MiB of 125189 MiB available); --memory-limit SIZE or off changes it | ceiling 6217113 session sides of 18 KiB (budget 109285 MiB of 125189 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1677 probes, least available 111753 MiB, process grew 14624 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 484000 | 968,000 | 125,189 | 111,753 | 14.2 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 14.2 KiB per side (concurrency 484000, 968,000 live sides) they hold 54 GiB, and the guard at its default needs about 62 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 484000: load 13.12, guest CPU busy 25.4%, steal 0.1%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
