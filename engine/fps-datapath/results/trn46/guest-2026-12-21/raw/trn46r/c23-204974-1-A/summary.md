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
| af_xdp | session_rate 204974 | 25,109,315 | 100.0% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 111,247 |

## Failed sessions

- **af_xdp session_rate 204974 failed by connect_timeout**: 7186143 of 25110704 sessions (28.6%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 204974: {'unexpected_reset': 3874182}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 204974, all lanes: handoff_out 203772341, handoff_in 203772341, handoff_dropped 1252, unowned 1388, rx_only_frames 0, dropped_owner_idle 796, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 15537
  - session_rate 204974 by lane: lane 0: tcp_frames 13677992, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12727273, handoff_in 12820909, handoff_dropped 24, unowned 448, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 19, drop_owner_age_max_us 15535, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 13561765, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12739105, handoff_in 12710938, handoff_dropped 69, unowned 48, rx_only_frames 0, ring_high_water 3361, dropped_owner_idle 49, drop_owner_age_max_us 13105, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 13508346, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12747243, handoff_in 12661123, handoff_dropped 128, unowned 26, rx_only_frames 0, ring_high_water 1957, dropped_owner_idle 57, drop_owner_age_max_us 12859, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 13764249, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12728282, handoff_in 12899772, handoff_dropped 43, unowned 96, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 36, drop_owner_age_max_us 12874, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 13536252, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12735694, handoff_in 12687413, handoff_dropped 122, unowned 34, rx_only_frames 0, ring_high_water 2804, dropped_owner_idle 102, drop_owner_age_max_us 15535, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 13593077, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12739388, handoff_in 12742197, handoff_dropped 75, unowned 86, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 38, drop_owner_age_max_us 12830, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 13871083, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12714379, handoff_in 13002096, handoff_dropped 70, unowned 112, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 67, drop_owner_age_max_us 12902, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 13691699, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12725985, handoff_in 12832991, handoff_dropped 90, unowned 66, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 59, drop_owner_age_max_us 13105, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 13580749, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12741359, handoff_in 12730966, handoff_dropped 52, unowned 60, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 24, drop_owner_age_max_us 12824, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 13409494, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12749898, handoff_in 12568134, handoff_dropped 97, unowned 92, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 62, drop_owner_age_max_us 12884, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 13473084, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12742135, handoff_in 12627849, handoff_dropped 66, unowned 50, rx_only_frames 0, ring_high_water 3181, dropped_owner_idle 33, drop_owner_age_max_us 12908, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 13619434, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12737650, handoff_in 12764838, handoff_dropped 53, unowned 58, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 35, drop_owner_age_max_us 12960, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 13399990, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12740470, handoff_in 12559572, handoff_dropped 98, unowned 48, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 98, drop_owner_age_max_us 13114, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 13552563, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12739792, handoff_in 12702697, handoff_dropped 113, unowned 42, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 41, drop_owner_age_max_us 13121, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 13731408, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12718469, handoff_in 12872225, handoff_dropped 65, unowned 54, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 24, drop_owner_age_max_us 12875, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 13431284, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12745219, handoff_in 12588621, handoff_dropped 87, unowned 68, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 52, drop_owner_age_max_us 15537, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 204974: both: ceiling 6277187 session sides of 18 KiB (budget 110341 MiB of 126396 MiB available); --memory-limit SIZE or off changes it | ceiling 6277187 session sides of 18 KiB (budget 110341 MiB of 126396 MiB available), peak live 649793, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12673 probes, least available 99799 MiB, process grew 26534 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 204974 | 649,793 | 126,396 | 99,799 | 41.9 | 0 | no |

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

- af_xdp session_rate 204974: load 22.59, guest CPU busy 81.5%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
