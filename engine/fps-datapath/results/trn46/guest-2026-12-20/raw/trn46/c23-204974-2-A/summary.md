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
| session_rate | not run | 166,033 |

## Failed sessions

- **af_xdp session_rate 204974 failed by connect_timeout**: 2791687 of 25110704 sessions (11.1%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 204974: {'unexpected_reset': 1733780}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 204974, all lanes: handoff_out 210317888, handoff_in 210317888, handoff_dropped 1870, unowned 1802, rx_only_frames 0, dropped_owner_idle 1302, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 13748
  - session_rate 204974 by lane: lane 0: tcp_frames 14143913, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13140103, handoff_in 13259438, handoff_dropped 65, unowned 464, rx_only_frames 0, ring_high_water 3120, dropped_owner_idle 63, drop_owner_age_max_us 11470, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 14125677, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13138601, handoff_in 13241279, handoff_dropped 155, unowned 30, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 66, drop_owner_age_max_us 13748, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 14146324, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13137226, handoff_in 13259465, handoff_dropped 85, unowned 56, rx_only_frames 0, ring_high_water 2822, dropped_owner_idle 43, drop_owner_age_max_us 10718, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 14026872, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13146436, handoff_in 13148426, handoff_dropped 194, unowned 34, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 71, drop_owner_age_max_us 10965, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 14015218, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13142965, handoff_in 13137880, handoff_dropped 138, unowned 38, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 93, drop_owner_age_max_us 12105, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 13983420, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13143887, handoff_in 13109232, handoff_dropped 77, unowned 64, rx_only_frames 0, ring_high_water 3456, dropped_owner_idle 71, drop_owner_age_max_us 12130, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 14095172, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13138470, handoff_in 13213947, handoff_dropped 262, unowned 120, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 229, drop_owner_age_max_us 12143, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 14030338, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13135030, handoff_in 13151491, handoff_dropped 97, unowned 222, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 86, drop_owner_age_max_us 12116, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 14071973, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13146091, handoff_in 13191623, handoff_dropped 95, unowned 100, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 95, drop_owner_age_max_us 12128, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 13937105, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13151412, handoff_in 13064515, handoff_dropped 116, unowned 80, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 77, drop_owner_age_max_us 12128, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 13937209, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13156364, handoff_in 13064406, handoff_dropped 55, unowned 46, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 47, drop_owner_age_max_us 12089, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 13935530, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13155054, handoff_in 13062512, handoff_dropped 116, unowned 264, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 75, drop_owner_age_max_us 12134, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 13992950, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13145791, handoff_in 13116545, handoff_dropped 112, unowned 68, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 84, drop_owner_age_max_us 11474, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 13947718, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13149763, handoff_in 13075127, handoff_dropped 101, unowned 48, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 70, drop_owner_age_max_us 12109, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 14034831, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13142682, handoff_in 13157193, handoff_dropped 47, unowned 50, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 14, drop_owner_age_max_us 11469, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 13938360, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 13148013, handoff_in 13064809, handoff_dropped 155, unowned 118, rx_only_frames 0, ring_high_water 2493, dropped_owner_idle 118, drop_owner_age_max_us 11469, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 204974: both: ceiling 6279418 session sides of 18 KiB (budget 110380 MiB of 126441 MiB available); --memory-limit SIZE or off changes it | ceiling 6279418 session sides of 18 KiB (budget 110380 MiB of 126441 MiB available), peak live 624619, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12615 probes, least available 104633 MiB, process grew 21665 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 204974 | 624,619 | 126,441 | 104,633 | 35.8 | 0 | no |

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

- af_xdp session_rate 204974: load 22.79, guest CPU busy 84.3%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
