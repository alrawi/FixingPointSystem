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
| session_rate | not run | 85,084 |

## Failed sessions

- **af_xdp session_rate 248018 failed by connect_timeout**: 15493237 of 30384442 sessions (51.0%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 248018: {'unexpected_reset': 3906387}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 248018, all lanes: handoff_out 223696680, handoff_in 223696680, handoff_dropped 878, unowned 1421, rx_only_frames 0, dropped_owner_idle 394, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 11133
  - session_rate 248018 by lane: lane 0: tcp_frames 14923721, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13979838, handoff_in 13990270, handoff_dropped 55, unowned 452, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 8, drop_owner_age_max_us 4505, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 14964772, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13975887, handoff_in 14027044, handoff_dropped 51, unowned 20, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 14, drop_owner_age_max_us 11133, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 15222970, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13965117, handoff_in 14269222, handoff_dropped 31, unowned 60, rx_only_frames 0, ring_high_water 3416, dropped_owner_idle 13, drop_owner_age_max_us 10866, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 15037736, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13973880, handoff_in 14094547, handoff_dropped 34, unowned 102, rx_only_frames 0, ring_high_water 3502, dropped_owner_idle 13, drop_owner_age_max_us 8792, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 14781846, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13985578, handoff_in 13856329, handoff_dropped 17, unowned 42, rx_only_frames 0, ring_high_water 3541, dropped_owner_idle 3, drop_owner_age_max_us 10800, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 14870282, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13981243, handoff_in 13939483, handoff_dropped 197, unowned 56, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 75, drop_owner_age_max_us 10963, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 14951996, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13979277, handoff_in 14016054, handoff_dropped 47, unowned 86, rx_only_frames 0, ring_high_water 3994, dropped_owner_idle 23, drop_owner_age_max_us 10846, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 14974935, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13974813, handoff_in 14037238, handoff_dropped 64, unowned 112, rx_only_frames 0, ring_high_water 3050, dropped_owner_idle 52, drop_owner_age_max_us 4515, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 14963278, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13978531, handoff_in 14027258, handoff_dropped 77, unowned 105, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 16, drop_owner_age_max_us 8794, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 14749726, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13996278, handoff_in 13825313, handoff_dropped 29, unowned 88, rx_only_frames 0, ring_high_water 3424, dropped_owner_idle 22, drop_owner_age_max_us 8789, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 14962009, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13980362, handoff_in 14024444, handoff_dropped 36, unowned 42, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 23, drop_owner_age_max_us 8793, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 14572628, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 14007382, handoff_in 13661135, handoff_dropped 77, unowned 46, rx_only_frames 0, ring_high_water 3065, dropped_owner_idle 68, drop_owner_age_max_us 11130, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 14796032, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13984466, handoff_in 13869444, handoff_dropped 13, unowned 26, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 44, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 14902942, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13983797, handoff_in 13969843, handoff_dropped 47, unowned 78, rx_only_frames 0, ring_high_water 3764, dropped_owner_idle 32, drop_owner_age_max_us 10856, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 15174731, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13960030, handoff_in 14225205, handoff_dropped 23, unowned 54, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 11, drop_owner_age_max_us 8782, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 14791657, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13990201, handoff_in 13863851, handoff_dropped 80, unowned 52, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 21, drop_owner_age_max_us 8736, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 248018: both: ceiling 6277998 session sides of 18 KiB (budget 110355 MiB of 126413 MiB available); --memory-limit SIZE or off changes it | ceiling 6277998 session sides of 18 KiB (budget 110355 MiB of 126413 MiB available), peak live 1013479, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12717 probes, least available 83070 MiB, process grew 43128 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 248018 | 1,013,479 | 126,413 | 83,070 | 43.8 | 0 | no |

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

- af_xdp session_rate 248018: load 23.52, guest CPU busy 80.9%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
