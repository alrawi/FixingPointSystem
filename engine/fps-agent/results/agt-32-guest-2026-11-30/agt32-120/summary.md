# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-43-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 90,038 (top of ladder) | n/a | 100,000 | n/a | 90.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 3 | 90,038 to 90,039 | 90,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 90,039 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 90000, all lanes: handoff_out 86339390, handoff_in 86339390, handoff_dropped 0, unowned 4, rx_only_frames 49334666, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12464616, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10789710, handoff_in 10793669, handoff_dropped 0, unowned 0, rx_only_frames 6153358, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12458350, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10807342, handoff_in 10789134, handoff_dropped 0, unowned 2, rx_only_frames 6178067, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12462279, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10805097, handoff_in 10786894, handoff_dropped 0, unowned 0, rx_only_frames 6169226, ring_high_water 101, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12468905, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10794370, handoff_in 10807329, handoff_dropped 0, unowned 0, rx_only_frames 6166158, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12452298, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10757195, handoff_in 10784686, handoff_dropped 0, unowned 0, rx_only_frames 6139511, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12464288, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10787953, handoff_in 10790662, handoff_dropped 0, unowned 0, rx_only_frames 6173689, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12476928, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10790579, handoff_in 10802417, handoff_dropped 0, unowned 0, rx_only_frames 6170500, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12462722, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10807144, handoff_in 10784599, handoff_dropped 0, unowned 2, rx_only_frames 6184157, ring_high_water 99, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 90000, all lanes: handoff_out 86376756, handoff_in 86376756, handoff_dropped 0, unowned 4, rx_only_frames 49359402, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12458266, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10793714, handoff_in 10793878, handoff_dropped 0, unowned 0, rx_only_frames 6156947, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12469248, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10809646, handoff_in 10804173, handoff_dropped 0, unowned 2, rx_only_frames 6181774, ring_high_water 80, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12468321, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10808852, handoff_in 10795699, handoff_dropped 0, unowned 0, rx_only_frames 6171371, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12482014, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10798163, handoff_in 10824264, handoff_dropped 0, unowned 0, rx_only_frames 6169070, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12455468, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10759399, handoff_in 10794442, handoff_dropped 0, unowned 0, rx_only_frames 6141703, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12452682, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10795213, handoff_in 10785135, handoff_dropped 0, unowned 0, rx_only_frames 6177856, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12463141, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10798080, handoff_in 10797375, handoff_dropped 0, unowned 0, rx_only_frames 6173726, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12453685, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10813689, handoff_in 10781790, handoff_dropped 0, unowned 2, rx_only_frames 6186955, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 90000, all lanes: handoff_out 86318835, handoff_in 86318835, handoff_dropped 0, unowned 4, rx_only_frames 49323070, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 90000 by lane: lane 0: tcp_frames 12460367, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10783934, handoff_in 10794045, handoff_dropped 0, unowned 0, rx_only_frames 6151212, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 12457836, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10805534, handoff_in 10791546, handoff_dropped 0, unowned 2, rx_only_frames 6178261, ring_high_water 76, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 12463513, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10801464, handoff_in 10791907, handoff_dropped 0, unowned 0, rx_only_frames 6167104, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 12465550, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10792985, handoff_in 10806974, handoff_dropped 0, unowned 0, rx_only_frames 6165291, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 12441464, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10754027, handoff_in 10778474, handoff_dropped 0, unowned 0, rx_only_frames 6137046, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 12444881, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10786286, handoff_in 10777277, handoff_dropped 0, unowned 0, rx_only_frames 6172841, ring_high_water 118, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 12464718, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10790553, handoff_in 10795307, handoff_dropped 0, unowned 0, rx_only_frames 6170093, ring_high_water 79, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 12456523, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 10804052, handoff_in 10783305, handoff_dropped 0, unowned 2, rx_only_frames 6181222, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 90000: both: ceiling 709226 session sides of 18 KiB (budget 12466 MiB of 14540 MiB available); --memory-limit SIZE or off changes it | ceiling 709226 session sides of 18 KiB (budget 12466 MiB of 14540 MiB available), peak live 1353, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12261 probes, least available 14525 MiB, process grew 112 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 90000 repeat 2: both: ceiling 717779 session sides of 18 KiB (budget 12617 MiB of 14712 MiB available); --memory-limit SIZE or off changes it | ceiling 717779 session sides of 18 KiB (budget 12617 MiB of 14712 MiB available), peak live 768, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12260 probes, least available 14630 MiB, process grew 95 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 90000 repeat 3: both: ceiling 717228 session sides of 18 KiB (budget 12607 MiB of 14701 MiB available); --memory-limit SIZE or off changes it | ceiling 717228 session sides of 18 KiB (budget 12607 MiB of 14701 MiB available), peak live 786, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12263 probes, least available 14630 MiB, process grew 94 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 90000 | 1,353 | 14,540 | 14,525 | 11.4 | 0 | no |
| af_xdp | session_rate 90000 repeat 2 | 768 | 14,712 | 14,630 | 109.3 | 0 | no |
| af_xdp | session_rate 90000 repeat 3 | 786 | 14,701 | 14,630 | 92.5 | 0 | no |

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

- af_xdp session_rate 90000: load 9.97, guest CPU busy 92.0%, steal 0.0%, passed True
- af_xdp session_rate 90000 repeat 2: load 11.34, guest CPU busy 92.2%, steal 0.0%, passed True
- af_xdp session_rate 90000 repeat 3: load 13.16, guest CPU busy 92.1%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
