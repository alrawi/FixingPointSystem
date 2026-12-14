# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 110,068 (top of ladder) | n/a | 100,000 | n/a | 110.1% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 110,068 to 110,068 | 110,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 110,068 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 110000, all lanes: handoff_out 54003746, handoff_in 54003746, handoff_dropped 0, unowned 4, rx_only_frames 30864571, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 110000 by lane: lane 0: tcp_frames 7777357, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6743472, handoff_in 6747866, handoff_dropped 0, unowned 0, rx_only_frames 3849112, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 7773560, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6759502, handoff_in 6745520, handoff_dropped 0, unowned 2, rx_only_frames 3863438, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 7777045, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6758197, handoff_in 6742138, handoff_dropped 0, unowned 0, rx_only_frames 3858628, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 7787400, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6753782, handoff_in 6760815, handoff_dropped 0, unowned 0, rx_only_frames 3858071, ring_high_water 108, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 7793649, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6728453, handoff_in 6761375, handoff_dropped 0, unowned 0, rx_only_frames 3845569, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 7779209, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6743534, handoff_in 6747471, handoff_dropped 0, unowned 0, rx_only_frames 3860523, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 7784131, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6754695, handoff_in 6752602, handoff_dropped 0, unowned 0, rx_only_frames 3859198, ring_high_water 107, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 7780765, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 6762111, handoff_in 6745959, handoff_dropped 0, unowned 2, rx_only_frames 3870032, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 110000: both: ceiling 721692 session sides of 18 KiB (budget 12686 MiB of 14790 MiB available); --memory-limit SIZE or off changes it | ceiling 721692 session sides of 18 KiB (budget 12686 MiB of 14790 MiB available), peak live 1043, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6364 probes, least available 14693 MiB, process grew 108 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 110000 | 1,043 | 14,790 | 14,693 | 95.2 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- No concurrency level with a guard figure, so no cost per side is measured.

## Sysctls of the client and the server namespace

- af_xdp fs.nr_open: client 2147483584 (same)
- af_xdp net.core.rmem_max: client 4194304 (same)
- af_xdp net.core.somaxconn: client 4096 (same)
- af_xdp net.core.wmem_max: client 4194304 (same)
- af_xdp net.ipv4.ip_local_port_range: client 32768 60999 (same)
- af_xdp net.ipv4.tcp_congestion_control: client cubic (same)
- af_xdp net.ipv4.tcp_max_syn_backlog: client 1024 (same)
- af_xdp net.ipv4.tcp_max_tw_buckets: client 65536 (same)
- af_xdp net.ipv4.tcp_syncookies: client 1 (same)
- af_xdp net.ipv4.tcp_tw_reuse: client 2 (same)

## Ports and bound XDP mode

- af_xdp, client port `eth1`: driver virtio_net, MTU 1500, channels combined 8 of 16
- af_xdp, server port `eth2`: driver virtio_net, MTU 1500, channels combined 8 of 16
  - agent bound port client0 on `eth1`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE
  - agent bound port server0 on `eth2`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE

## Load of the host during the runs

- af_xdp session_rate 110000: load 12.85, guest CPU busy 94.1%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
