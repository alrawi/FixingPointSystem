# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 4,981 (top of ladder) | n/a | 100,000 | n/a | 5.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 4,981 to 4,981 | 5,000 | none | n/a | NO | YES |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 5000 | 612,500 | 99.7% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 4,981 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 5000, all lanes: handoff_out 5547551, handoff_in 5547551, handoff_dropped 0, unowned 1405, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 10, drop_owner_age_max_us 0
  - session_rate 5000 by lane: lane 0: tcp_frames 369336, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346750, handoff_in 346196, handoff_dropped 0, unowned 490, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 367045, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346845, handoff_in 344192, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 368014, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346797, handoff_in 344923, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 370478, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346540, handoff_in 347265, handoff_dropped 0, unowned 52, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 365982, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347075, handoff_in 343027, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 370334, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346666, handoff_in 347243, handoff_dropped 0, unowned 76, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 373410, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346371, handoff_in 349992, handoff_dropped 0, unowned 76, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 373389, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346281, handoff_in 350093, handoff_dropped 0, unowned 88, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 367346, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 347271, handoff_in 344371, handoff_dropped 0, unowned 67, rx_only_frames 0, ring_high_water 10, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 369075, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346768, handoff_in 345913, handoff_dropped 0, unowned 96, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 368884, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346980, handoff_in 345741, handoff_dropped 0, unowned 64, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 370348, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346806, handoff_in 347193, handoff_dropped 0, unowned 72, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 373227, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346581, handoff_in 349885, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 9, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 369447, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346736, handoff_in 346298, handoff_dropped 0, unowned 64, rx_only_frames 0, ring_high_water 8, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 372764, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346482, handoff_in 349492, handoff_dropped 0, unowned 58, rx_only_frames 0, ring_high_water 10, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 368845, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 346602, handoff_in 345727, handoff_dropped 0, unowned 54, rx_only_frames 0, ring_high_water 10, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 5000: both: ceiling 6281017 session sides of 18 KiB (budget 110408 MiB of 126473 MiB available); --memory-limit SIZE or off changes it | ceiling 6281017 session sides of 18 KiB (budget 110408 MiB of 126473 MiB available), peak live 42, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12403 probes, least available 126437 MiB, process grew 49 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 5000 | 42 | 126,473 | 126,437 | 877.7 | 0 | no |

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

- af_xdp session_rate 5000: load 3.12, guest CPU busy 14.2%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
