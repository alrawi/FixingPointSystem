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

- concurrency 484000, all lanes: handoff_out 5519313, handoff_in 5519313, handoff_dropped 676, unowned 212, rx_only_frames 0, dropped_owner_idle 676, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 16633
  - concurrency 484000 by lane: lane 0: tcp_frames 363518, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345069, handoff_in 340761, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 1381, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 369960, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344591, handoff_in 346836, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 1547, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 364418, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345048, handoff_in 341663, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 1703, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 368609, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344719, handoff_in 345575, handoff_dropped 27, unowned 58, rx_only_frames 0, ring_high_water 1288, dropped_owner_idle 27, drop_owner_age_max_us 15842, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 369794, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344612, handoff_in 346583, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 1396, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 366034, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345128, handoff_in 343219, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 2042, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 365560, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344948, handoff_in 342673, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 2851, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 364826, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344921, handoff_in 341990, handoff_dropped 10, unowned 6, rx_only_frames 0, ring_high_water 2290, dropped_owner_idle 10, drop_owner_age_max_us 12459, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 374561, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344618, handoff_in 351127, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 2511, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 371470, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344782, handoff_in 348213, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 369007, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345235, handoff_in 346007, handoff_dropped 6, unowned 14, rx_only_frames 0, ring_high_water 2944, dropped_owner_idle 6, drop_owner_age_max_us 16226, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 369077, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345029, handoff_in 345976, handoff_dropped 35, unowned 2, rx_only_frames 0, ring_high_water 3945, dropped_owner_idle 35, drop_owner_age_max_us 12743, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 369172, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345118, handoff_in 346154, handoff_dropped 270, unowned 4, rx_only_frames 0, ring_high_water 3911, dropped_owner_idle 270, drop_owner_age_max_us 15849, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 367740, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 344959, handoff_in 344655, handoff_dropped 170, unowned 2, rx_only_frames 0, ring_high_water 2993, dropped_owner_idle 170, drop_owner_age_max_us 16633, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 365320, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345285, handoff_in 342583, handoff_dropped 158, unowned 8, rx_only_frames 0, ring_high_water 2922, dropped_owner_idle 158, drop_owner_age_max_us 13981, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 368292, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 345251, handoff_in 345298, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 2706, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 484000: both: ceiling 6219161 session sides of 18 KiB (budget 109321 MiB of 125231 MiB available); --memory-limit SIZE or off changes it | ceiling 6219161 session sides of 18 KiB (budget 109321 MiB of 125231 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1659 probes, least available 111827 MiB, process grew 14587 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 484000 | 968,000 | 125,231 | 111,827 | 14.2 | 0 | no |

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

- af_xdp concurrency 484000: load 11.05, guest CPU busy 26.3%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
