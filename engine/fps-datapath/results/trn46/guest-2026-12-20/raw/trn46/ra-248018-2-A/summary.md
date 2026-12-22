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
| af_xdp | session_rate 248018 | 30,382,205 | 100.0% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 79,328 |

## Failed sessions

- **af_xdp session_rate 248018 failed by connect_timeout**: 15962416 of 30384442 sessions (52.5%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 248018: {'unexpected_reset': 4126088}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 248018, all lanes: handoff_out 222802028, handoff_in 222802028, handoff_dropped 1062, unowned 1937, rx_only_frames 0, dropped_owner_idle 954, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 17209
  - session_rate 248018 by lane: lane 0: tcp_frames 14959305, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13917576, handoff_in 14022585, handoff_dropped 49, unowned 496, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 42, drop_owner_age_max_us 17173, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 15037644, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13920199, handoff_in 14094967, handoff_dropped 155, unowned 54, rx_only_frames 0, ring_high_water 3851, dropped_owner_idle 142, drop_owner_age_max_us 11920, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 15104986, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13919738, handoff_in 14158155, handoff_dropped 36, unowned 44, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 23, drop_owner_age_max_us 17068, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 15036808, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13916265, handoff_in 14093583, handoff_dropped 141, unowned 80, rx_only_frames 0, ring_high_water 2838, dropped_owner_idle 132, drop_owner_age_max_us 17039, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 14879282, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13922521, handoff_in 13946488, handoff_dropped 43, unowned 74, rx_only_frames 0, ring_high_water 3788, dropped_owner_idle 43, drop_owner_age_max_us 17113, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 15178867, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13899262, handoff_in 14228144, handoff_dropped 68, unowned 115, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 68, drop_owner_age_max_us 17058, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 14930878, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13911936, handoff_in 13997868, handoff_dropped 30, unowned 108, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 20, drop_owner_age_max_us 17054, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 14928502, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13914885, handoff_in 13993286, handoff_dropped 41, unowned 128, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 31, drop_owner_age_max_us 17209, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 14758379, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13931484, handoff_in 13835297, handoff_dropped 156, unowned 106, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 154, drop_owner_age_max_us 17051, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 14556539, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13949793, handoff_in 13644485, handoff_dropped 10, unowned 76, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 2, drop_owner_age_max_us 17047, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 14801866, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13927630, handoff_in 13874697, handoff_dropped 15, unowned 54, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 15, drop_owner_age_max_us 17049, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 14658927, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13944602, handoff_in 13740019, handoff_dropped 41, unowned 286, rx_only_frames 0, ring_high_water 2864, dropped_owner_idle 13, drop_owner_age_max_us 17042, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 14684373, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13931933, handoff_in 13762707, handoff_dropped 87, unowned 54, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 87, drop_owner_age_max_us 17043, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 14667392, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13935863, handoff_in 13749361, handoff_dropped 32, unowned 54, rx_only_frames 0, ring_high_water 2888, dropped_owner_idle 28, drop_owner_age_max_us 17062, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 14619264, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13932491, handoff_in 13705220, handoff_dropped 67, unowned 96, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 67, drop_owner_age_max_us 11883, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 14887800, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13925850, handoff_in 13955166, handoff_dropped 91, unowned 112, rx_only_frames 0, ring_high_water 3212, dropped_owner_idle 87, drop_owner_age_max_us 17098, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 248018: both: ceiling 6279126 session sides of 18 KiB (budget 110375 MiB of 126435 MiB available); --memory-limit SIZE or off changes it | ceiling 6279126 session sides of 18 KiB (budget 110375 MiB of 126435 MiB available), peak live 1012552, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12712 probes, least available 82992 MiB, process grew 43133 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 248018 | 1,012,552 | 126,435 | 82,992 | 43.9 | 0 | no |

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

- af_xdp session_rate 248018: load 23.68, guest CPU busy 80.6%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
