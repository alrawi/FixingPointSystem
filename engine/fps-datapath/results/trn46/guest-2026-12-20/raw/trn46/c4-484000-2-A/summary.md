# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | no level passed in every repeat | n/a | 2,000,000 | n/a | 0.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 0 to 0 | none | none | n/a | NO | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 484,000 |

## Failed sessions

- af_xdp concurrency 484000: {'unexpected_reset': 283585}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 484000, all lanes: handoff_out 7612262, handoff_in 7612262, handoff_dropped 0, unowned 235, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - concurrency 484000 by lane: lane 0: tcp_frames 494268, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 476465, handoff_in 463397, handoff_dropped 0, unowned 70, rx_only_frames 0, ring_high_water 733, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 471156, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 478074, handoff_in 441681, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 1064, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 507278, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 475875, handoff_in 475673, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 729, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 509854, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 475428, handoff_in 477688, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 770, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 510566, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 476015, handoff_in 478582, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 664, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 488130, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 477653, handoff_in 457366, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 1174, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 509299, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 476258, handoff_in 477340, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 855, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 476422, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 478327, handoff_in 446958, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 756, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 505686, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 475249, handoff_in 474049, handoff_dropped 0, unowned 11, rx_only_frames 0, ring_high_water 1100, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 527235, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 473855, handoff_in 494396, handoff_dropped 0, unowned 20, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 506225, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 475830, handoff_in 474420, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 721, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 527129, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 473527, handoff_in 493995, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 793, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 528996, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 474602, handoff_in 495846, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 725, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 512237, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 475039, handoff_in 480319, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 554, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 523818, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 474914, handoff_in 491152, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 1785, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 521759, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 475151, handoff_in 489400, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 917, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 484000: both: ceiling 6222364 session sides of 18 KiB (budget 109377 MiB of 125295 MiB available); --memory-limit SIZE or off changes it | ceiling 6222364 session sides of 18 KiB (budget 109377 MiB of 125295 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1896 probes, least available 111150 MiB, process grew 15259 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 484000 | 968,000 | 125,295 | 111,150 | 15.0 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 15.0 KiB per side (concurrency 484000, 968,000 live sides) they hold 57 GiB, and the guard at its default needs about 66 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 484000: load 9.91, guest CPU busy 32.9%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
