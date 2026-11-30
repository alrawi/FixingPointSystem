# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-43-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 90,039 (top of ladder) | n/a | 100,000 | n/a | 90.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 3 | 90,039 to 90,040 | 90,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 90,040 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 90000, all lanes: handoff_out 86641763, handoff_in 86641763, handoff_dropped 0, unowned 4, rx_only_frames 49505666, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12516812, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10824843, handoff_in 10838948, handoff_dropped 0, unowned 0, rx_only_frames 6173837, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12523492, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10841633, handoff_in 10845499, handoff_dropped 0, unowned 2, rx_only_frames 6200034, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12493868, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10845233, handoff_in 10813745, handoff_dropped 0, unowned 0, rx_only_frames 6190698, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12493462, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10837296, handoff_in 10829074, handoff_dropped 0, unowned 0, rx_only_frames 6188174, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12496719, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10792917, handoff_in 10824364, handoff_dropped 0, unowned 0, rx_only_frames 6160547, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12510161, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10824273, handoff_in 10831064, handoff_dropped 0, unowned 0, rx_only_frames 6195033, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12520568, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10830345, handoff_in 10841384, handoff_dropped 0, unowned 0, rx_only_frames 6192180, ring_high_water 137, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12499720, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10845223, handoff_in 10817685, handoff_dropped 0, unowned 2, rx_only_frames 6205163, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 90000, all lanes: handoff_out 86738565, handoff_in 86738565, handoff_dropped 0, unowned 4, rx_only_frames 49561579, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12511955, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10838790, handoff_in 10837064, handoff_dropped 0, unowned 0, rx_only_frames 6181806, ring_high_water 88, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12511628, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10856681, handoff_in 10838474, handoff_dropped 0, unowned 2, rx_only_frames 6205820, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12493698, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10860471, handoff_in 10816076, handoff_dropped 0, unowned 0, rx_only_frames 6198724, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12517441, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10847415, handoff_in 10852555, handoff_dropped 0, unowned 0, rx_only_frames 6194515, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12522588, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10803361, handoff_in 10850156, handoff_dropped 0, unowned 0, rx_only_frames 6167441, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12520557, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10836943, handoff_in 10842575, handoff_dropped 0, unowned 0, rx_only_frames 6202909, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12540820, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10840435, handoff_in 10861130, handoff_dropped 0, unowned 0, rx_only_frames 6199341, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12523474, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10854469, handoff_in 10840535, handoff_dropped 0, unowned 2, rx_only_frames 6211023, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 90000, all lanes: handoff_out 86785271, handoff_in 86785271, handoff_dropped 0, unowned 4, rx_only_frames 49591406, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12520123, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10843519, handoff_in 10843811, handoff_dropped 0, unowned 0, rx_only_frames 6184469, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12524754, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10863415, handoff_in 10848801, handoff_dropped 0, unowned 2, rx_only_frames 6210750, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12518127, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10863113, handoff_in 10835215, handoff_dropped 0, unowned 0, rx_only_frames 6200569, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12525820, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10851155, handoff_in 10860089, handoff_dropped 0, unowned 0, rx_only_frames 6197976, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12512398, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10811317, handoff_in 10839868, handoff_dropped 0, unowned 0, rx_only_frames 6170977, ring_high_water 117, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12522460, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10842425, handoff_in 10844545, handoff_dropped 0, unowned 0, rx_only_frames 6205654, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12550941, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10847659, handoff_in 10869565, handoff_dropped 0, unowned 0, rx_only_frames 6204456, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12527831, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10862668, handoff_in 10843377, handoff_dropped 0, unowned 2, rx_only_frames 6216555, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 90000: both: ceiling 617271 session sides of 18 KiB (budget 10850 MiB of 12693 MiB available); --memory-limit SIZE or off changes it | ceiling 617271 session sides of 18 KiB (budget 10850 MiB of 12693 MiB available), peak live 1601, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12254 probes, least available 12687 MiB, process grew 104 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 90000 repeat 2: both: ceiling 628736 session sides of 18 KiB (budget 11052 MiB of 12923 MiB available); --memory-limit SIZE or off changes it | ceiling 628736 session sides of 18 KiB (budget 11052 MiB of 12923 MiB available), peak live 1165, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12253 probes, least available 12850 MiB, process grew 98 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 90000 repeat 3: both: ceiling 628534 session sides of 18 KiB (budget 11048 MiB of 12919 MiB available); --memory-limit SIZE or off changes it | ceiling 628534 session sides of 18 KiB (budget 11048 MiB of 12919 MiB available), peak live 3354, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12254 probes, least available 12560 MiB, process grew 200 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 90000 | 1,601 | 12,693 | 12,687 | 3.8 | 0 | no |
| af_xdp | session_rate 90000 repeat 2 | 1,165 | 12,923 | 12,850 | 64.2 | 0 | no |
| af_xdp | session_rate 90000 repeat 3 | 3,354 | 12,919 | 12,560 | 109.6 | 0 | no |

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

- af_xdp session_rate 90000: load 11.31, guest CPU busy 92.8%, steal 0.0%, passed True
- af_xdp session_rate 90000 repeat 2: load 12.9, guest CPU busy 92.9%, steal 0.0%, passed True
- af_xdp session_rate 90000 repeat 3: load 12.74, guest CPU busy 92.7%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
