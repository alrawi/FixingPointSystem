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
| concurrency | not run | 2,000,000 |

## Failed sessions

- **af_xdp concurrency 2e+06 failed by connect_timeout**: 140808 of 2134405 sessions (6.6%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp concurrency 2e+06: {'internal': 31}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 2e+06, all lanes: handoff_out 28204202, handoff_in 28204202, handoff_dropped 615411, unowned 342, rx_only_frames 0, dropped_owner_idle 589891, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 71508
  - concurrency 2e+06 by lane: lane 0: tcp_frames 1889723, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1788526, handoff_in 1770751, handoff_dropped 52570, unowned 112, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 51148, drop_owner_age_max_us 64463, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 1810339, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1793510, handoff_in 1696959, handoff_dropped 46362, unowned 16, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 44700, drop_owner_age_max_us 71450, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 1839071, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1773470, handoff_in 1724617, handoff_dropped 46864, unowned 0, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 44182, drop_owner_age_max_us 66749, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 1818018, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1787985, handoff_in 1703497, handoff_dropped 55757, unowned 12, rx_only_frames 0, ring_high_water 3979, dropped_owner_idle 53147, drop_owner_age_max_us 67140, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 1923663, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1760928, handoff_in 1805031, handoff_dropped 54259, unowned 10, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 51937, drop_owner_age_max_us 71359, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 1842707, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1793243, handoff_in 1726258, handoff_dropped 53721, unowned 30, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 50819, drop_owner_age_max_us 69894, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 1909532, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1767427, handoff_in 1793399, handoff_dropped 57653, unowned 20, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 54500, drop_owner_age_max_us 65124, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 1841707, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1792891, handoff_in 1726374, handoff_dropped 53092, unowned 16, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 50924, drop_owner_age_max_us 61426, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 1918834, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1769051, handoff_in 1799652, handoff_dropped 44705, unowned 12, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 43504, drop_owner_age_max_us 71261, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 1885163, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1728555, handoff_in 1771600, handoff_dropped 11882, unowned 24, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 11606, drop_owner_age_max_us 63303, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 1892402, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1733439, handoff_in 1779687, handoff_dropped 16856, unowned 10, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 16511, drop_owner_age_max_us 57583, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 1885732, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1737286, handoff_in 1771202, handoff_dropped 17388, unowned 32, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 17023, drop_owner_age_max_us 63906, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 1898028, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1743011, handoff_in 1783138, handoff_dropped 27107, unowned 12, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 26436, drop_owner_age_max_us 59098, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 1888381, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1740715, handoff_in 1774960, handoff_dropped 20145, unowned 6, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 19324, drop_owner_age_max_us 71508, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 1957646, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1744738, handoff_in 1838329, handoff_dropped 40323, unowned 14, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 37625, drop_owner_age_max_us 69692, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 1851046, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1749427, handoff_in 1738748, handoff_dropped 16727, unowned 16, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 16505, drop_owner_age_max_us 54840, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 2e+06: both: ceiling 6229208 session sides of 18 KiB (budget 109497 MiB of 125432 MiB available); --memory-limit SIZE or off changes it | ceiling 6229208 session sides of 18 KiB (budget 109497 MiB of 125432 MiB available), peak live 3988963, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 3258 probes, least available 64600 MiB, process grew 61569 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 2e+06 | 3,988,963 | 125,432 | 64,600 | 15.6 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 15.6 KiB per side (concurrency 2e+06, 3,988,963 live sides) they hold 60 GiB, and the guard at its default needs about 68 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 2e+06: load 15.92, guest CPU busy 51.9%, steal 0.1%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
