# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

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
| af_xdp | session_rate 169400 | 10,587,500 | 81.0% | OFFER BOUND |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 70,794 |

## Failed sessions

- **af_xdp session_rate 169400 failed by connect_timeout**: 2128019 of 8574203 sessions (24.8%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 169400: {'internal': 390910, 'unexpected_reset': 1447599}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 169400, all lanes: handoff_out 61887230, handoff_in 61887230, handoff_dropped 0, unowned 6, rx_only_frames 35291413, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 2407, drop_owner_age_max_us 0
  - session_rate 169400 by lane: lane 0: tcp_frames 8763566, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 7743309, handoff_in 7632828, handoff_dropped 0, unowned 1, rx_only_frames 4404404, ring_high_water 2407, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 8499226, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 7788337, handoff_in 7411664, handoff_dropped 0, unowned 3, rx_only_frames 4414530, ring_high_water 1244, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 8981279, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 7726289, handoff_in 7825249, handoff_dropped 0, unowned 0, rx_only_frames 4407873, ring_high_water 1175, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 8928701, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 7730618, handoff_in 7791538, handoff_dropped 0, unowned 0, rx_only_frames 4410343, ring_high_water 1698, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 9504246, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 7628688, handoff_in 8286873, handoff_dropped 0, unowned 0, rx_only_frames 4395617, ring_high_water 1144, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 8631559, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 7771326, handoff_in 7518780, handoff_dropped 0, unowned 0, rx_only_frames 4419129, ring_high_water 1381, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 8909879, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 7739516, handoff_in 7758293, handoff_dropped 0, unowned 0, rx_only_frames 4418262, ring_high_water 2102, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 8798898, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 7759147, handoff_in 7662005, handoff_dropped 0, unowned 2, rx_only_frames 4421255, ring_high_water 1446, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 169400: both: ceiling 710342 session sides of 18 KiB (budget 12486 MiB of 14562 MiB available); --memory-limit SIZE or off changes it | ceiling 710342 session sides of 18 KiB (budget 12486 MiB of 14562 MiB available), peak live 378811, refused 2742097 (ceiling 0, memory pressure 0, process memory 723815, of them accepts 332905, never started 0, held back by the open loop cap 2018282), 6341 probes, least available 2162 MiB, process grew 12494 MiB at most, refusals waiting 256 at most | refused 2742097 session sides (723815 because the process grew by its budget of 12486 MiB, 2018282 starts that the open loop cap held back), so the verdict is fail whatever the criteria say

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 169400 | 378,811 | 14,562 | 2,162 | 33.5 | 2,742,097 | memory bound |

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

- af_xdp session_rate 169400: load 9.39, guest CPU busy 83.3%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
