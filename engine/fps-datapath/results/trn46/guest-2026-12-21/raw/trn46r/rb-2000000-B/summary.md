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
| concurrency | not run | 1,999,993 |

## Failed sessions

- **af_xdp concurrency 2e+06 failed by connect_timeout**: 139446 of 2134177 sessions (6.5%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp concurrency 2e+06: {'internal': 39}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 2e+06, all lanes: handoff_out 28563198, handoff_in 28563198, handoff_dropped 674523, unowned 365, rx_only_frames 0, dropped_owner_idle 641040, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 77027
  - concurrency 2e+06 by lane: lane 0: tcp_frames 1915728, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1831065, handoff_in 1794246, handoff_dropped 55352, unowned 126, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 52731, drop_owner_age_max_us 72690, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 1925825, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1800956, handoff_in 1807492, handoff_dropped 65389, unowned 18, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 61908, drop_owner_age_max_us 72170, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 1872810, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1794276, handoff_in 1756869, handoff_dropped 53519, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 51903, drop_owner_age_max_us 77027, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 1904792, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1811321, handoff_in 1784952, handoff_dropped 60749, unowned 12, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 57701, drop_owner_age_max_us 71624, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 1899505, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1787794, handoff_in 1781903, handoff_dropped 62657, unowned 22, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 58603, drop_owner_age_max_us 70638, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 1947767, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1811232, handoff_in 1826530, handoff_dropped 62171, unowned 10, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 57411, drop_owner_age_max_us 66385, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 1872363, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1821482, handoff_in 1754937, handoff_dropped 65170, unowned 19, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 63683, drop_owner_age_max_us 66711, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 1857689, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1814647, handoff_in 1740908, handoff_dropped 69281, unowned 20, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 66433, drop_owner_age_max_us 66849, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 1924207, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1775667, handoff_in 1807078, handoff_dropped 25227, unowned 22, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 24156, drop_owner_age_max_us 76869, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 1893451, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1753278, handoff_in 1780518, handoff_dropped 17710, unowned 22, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 16219, drop_owner_age_max_us 69366, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 1907978, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1760363, handoff_in 1793813, handoff_dropped 26672, unowned 12, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 25734, drop_owner_age_max_us 64439, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 1902934, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1738670, handoff_in 1789315, handoff_dropped 19198, unowned 18, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 18446, drop_owner_age_max_us 72650, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 1893424, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1760729, handoff_in 1779541, handoff_dropped 24468, unowned 10, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 22765, drop_owner_age_max_us 67629, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 1898873, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1777136, handoff_in 1784298, handoff_dropped 19845, unowned 12, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 18402, drop_owner_age_max_us 67700, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 1916666, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1753355, handoff_in 1801396, handoff_dropped 31838, unowned 26, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 29940, drop_owner_age_max_us 68809, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 1893641, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1771227, handoff_in 1779402, handoff_dropped 15277, unowned 10, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 15005, drop_owner_age_max_us 75620, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 2e+06: both: ceiling 6229951 session sides of 18 KiB (budget 109510 MiB of 125447 MiB available); --memory-limit SIZE or off changes it | ceiling 6229951 session sides of 18 KiB (budget 109510 MiB of 125447 MiB available), peak live 3991073, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 3331 probes, least available 64449 MiB, process grew 61712 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 2e+06 | 3,991,073 | 125,447 | 64,449 | 15.7 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 15.7 KiB per side (concurrency 2e+06, 3,991,073 live sides) they hold 60 GiB, and the guard at its default needs about 69 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 2e+06: load 13.47, guest CPU busy 51.9%, steal 0.1%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
