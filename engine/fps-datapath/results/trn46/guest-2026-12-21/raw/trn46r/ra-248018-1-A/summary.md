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
| session_rate | not run | 82,521 |

## Failed sessions

- **af_xdp session_rate 248018 failed by connect_timeout**: 15762516 of 30384442 sessions (51.9%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 248018: {'expect_timeout': 27, 'unexpected_reset': 3947936}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 248018, all lanes: handoff_out 223732868, handoff_in 223732868, handoff_dropped 3154, unowned 1436, rx_only_frames 0, dropped_owner_idle 2601, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 13871
  - session_rate 248018 by lane: lane 0: tcp_frames 14994271, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13981305, handoff_in 14056838, handoff_dropped 499, unowned 470, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 144, drop_owner_age_max_us 13833, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 14971692, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13973546, handoff_in 14034335, handoff_dropped 182, unowned 40, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 174, drop_owner_age_max_us 13857, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 15143903, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13974455, handoff_in 14194181, handoff_dropped 139, unowned 62, rx_only_frames 0, ring_high_water 2942, dropped_owner_idle 133, drop_owner_age_max_us 13775, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 14745644, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13993214, handoff_in 13820516, handoff_dropped 154, unowned 44, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 150, drop_owner_age_max_us 13846, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 15331658, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13954303, handoff_in 14369744, handoff_dropped 329, unowned 30, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 319, drop_owner_age_max_us 13760, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 14755490, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13987186, handoff_in 13833035, handoff_dropped 219, unowned 79, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 199, drop_owner_age_max_us 13857, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 15040378, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13973963, handoff_in 14099345, handoff_dropped 128, unowned 78, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 127, drop_owner_age_max_us 13858, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 14928046, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13977480, handoff_in 13992042, handoff_dropped 263, unowned 102, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 261, drop_owner_age_max_us 13863, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 14812310, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13993890, handoff_in 13886431, handoff_dropped 0, unowned 107, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 14776824, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13997916, handoff_in 13849708, handoff_dropped 172, unowned 72, rx_only_frames 0, ring_high_water 3016, dropped_owner_idle 160, drop_owner_age_max_us 13865, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 14763489, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 14002687, handoff_in 13838416, handoff_dropped 155, unowned 48, rx_only_frames 0, ring_high_water 3106, dropped_owner_idle 130, drop_owner_age_max_us 13871, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 14610376, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 14006460, handoff_in 13694499, handoff_dropped 194, unowned 60, rx_only_frames 0, ring_high_water 3186, dropped_owner_idle 171, drop_owner_age_max_us 13766, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 14865503, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13984422, handoff_in 13934160, handoff_dropped 154, unowned 42, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 139, drop_owner_age_max_us 13856, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 15058423, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13976821, handoff_in 14116014, handoff_dropped 212, unowned 74, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 212, drop_owner_age_max_us 13723, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 14853254, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13980142, handoff_in 13922791, handoff_dropped 164, unowned 72, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 152, drop_owner_age_max_us 13848, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 15033009, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13975078, handoff_in 14090813, handoff_dropped 190, unowned 56, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 130, drop_owner_age_max_us 11347, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 248018: both: ceiling 6279923 session sides of 18 KiB (budget 110389 MiB of 126451 MiB available); --memory-limit SIZE or off changes it | ceiling 6279923 session sides of 18 KiB (budget 110389 MiB of 126451 MiB available), peak live 995498, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 13053 probes, least available 83290 MiB, process grew 42990 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 248018 | 995,498 | 126,451 | 83,290 | 44.4 | 0 | no |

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

- af_xdp session_rate 248018: load 23.27, guest CPU busy 78.8%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
