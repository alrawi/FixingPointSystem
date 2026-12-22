# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 46,634 (top of ladder) | n/a | 100,000 | n/a | 46.6% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 46,634 to 46,634 | 46,600 | none | n/a | NO | YES |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 46600 | 2,912,500 | 100.0% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 46,634 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 46600, all lanes: handoff_out 25263196, handoff_in 25263196, handoff_dropped 0, unowned 2291, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 24, drop_owner_age_max_us 0
  - session_rate 46600 by lane: lane 0: tcp_frames 1680630, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1579284, handoff_in 1575707, handoff_dropped 0, unowned 218, rx_only_frames 0, ring_high_water 19, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 1681058, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1579084, handoff_in 1575936, handoff_dropped 0, unowned 26, rx_only_frames 0, ring_high_water 22, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 1683521, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1578920, handoff_in 1578295, handoff_dropped 0, unowned 140, rx_only_frames 0, ring_high_water 24, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 1696009, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1578318, handoff_in 1590010, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 1682789, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1578204, handoff_in 1577592, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 17, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 1686525, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1578754, handoff_in 1581160, handoff_dropped 0, unowned 35, rx_only_frames 0, ring_high_water 17, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 1687911, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1578562, handoff_in 1582541, handoff_dropped 0, unowned 52, rx_only_frames 0, ring_high_water 21, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 1690195, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1578194, handoff_in 1584454, handoff_dropped 0, unowned 328, rx_only_frames 0, ring_high_water 19, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 1672402, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1579915, handoff_in 1567896, handoff_dropped 0, unowned 238, rx_only_frames 0, ring_high_water 20, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 1689471, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1579428, handoff_in 1583804, handoff_dropped 0, unowned 38, rx_only_frames 0, ring_high_water 20, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 1681760, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1579371, handoff_in 1576503, handoff_dropped 0, unowned 82, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 1684218, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1579231, handoff_in 1578841, handoff_dropped 0, unowned 890, rx_only_frames 0, ring_high_water 21, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 1689395, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1578523, handoff_in 1583766, handoff_dropped 0, unowned 112, rx_only_frames 0, ring_high_water 19, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 1681008, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1579349, handoff_in 1575961, handoff_dropped 0, unowned 32, rx_only_frames 0, ring_high_water 19, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 1681550, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1579280, handoff_in 1576497, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 21, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 1679293, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1578779, handoff_in 1574233, handoff_dropped 0, unowned 26, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 46600: both: ceiling 6280867 session sides of 18 KiB (budget 110405 MiB of 126470 MiB available); --memory-limit SIZE or off changes it | ceiling 6280867 session sides of 18 KiB (budget 110405 MiB of 126470 MiB available), peak live 143, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6431 probes, least available 126459 MiB, process grew 80 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 46600 | 143 | 126,470 | 126,459 | 78.8 | 0 | no |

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

- af_xdp session_rate 46600: load 12.52, guest CPU busy 63.1%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
