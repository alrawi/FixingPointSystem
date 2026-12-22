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
| session_rate | not run | 178,492 |

## Failed sessions

- **af_xdp session_rate 248018 failed by connect_timeout**: 6253903 of 30384442 sessions (20.6%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 248018: {'unexpected_reset': 2019075}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 248018, all lanes: handoff_out 243570373, handoff_in 243570373, handoff_dropped 800, unowned 1475, rx_only_frames 0, dropped_owner_idle 800, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 8207
  - session_rate 248018 by lane: lane 0: tcp_frames 16246295, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15224434, handoff_in 15230330, handoff_dropped 46, unowned 462, rx_only_frames 0, ring_high_water 3847, dropped_owner_idle 46, drop_owner_age_max_us 7678, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 16375102, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15218011, handoff_in 15350715, handoff_dropped 37, unowned 46, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 37, drop_owner_age_max_us 7733, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 16304697, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15219729, handoff_in 15283229, handoff_dropped 163, unowned 62, rx_only_frames 0, ring_high_water 2672, dropped_owner_idle 163, drop_owner_age_max_us 7714, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 16343825, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15217247, handoff_in 15320282, handoff_dropped 51, unowned 58, rx_only_frames 0, ring_high_water 2688, dropped_owner_idle 51, drop_owner_age_max_us 7806, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 16236309, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15219744, handoff_in 15220876, handoff_dropped 45, unowned 28, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 45, drop_owner_age_max_us 7812, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 16395385, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15209150, handoff_in 15370373, handoff_dropped 35, unowned 88, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 35, drop_owner_age_max_us 7761, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 16081792, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15228345, handoff_in 15076199, handoff_dropped 30, unowned 86, rx_only_frames 0, ring_high_water 3133, dropped_owner_idle 30, drop_owner_age_max_us 5343, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 16399532, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15207379, handoff_in 15372293, handoff_dropped 54, unowned 118, rx_only_frames 0, ring_high_water 3334, dropped_owner_idle 54, drop_owner_age_max_us 8051, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 16245734, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15228423, handoff_in 15230226, handoff_dropped 17, unowned 95, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 17, drop_owner_age_max_us 5264, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 16141181, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15234558, handoff_in 15130137, handoff_dropped 113, unowned 92, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 113, drop_owner_age_max_us 8149, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 16280420, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15222085, handoff_in 15260576, handoff_dropped 55, unowned 34, rx_only_frames 0, ring_high_water 3687, dropped_owner_idle 55, drop_owner_age_max_us 7700, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 16000841, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15243652, handoff_in 15000055, handoff_dropped 17, unowned 68, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 17, drop_owner_age_max_us 5323, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 16240549, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15218702, handoff_in 15223478, handoff_dropped 23, unowned 34, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 23, drop_owner_age_max_us 7742, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 16233660, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15226528, handoff_in 15218933, handoff_dropped 55, unowned 96, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 55, drop_owner_age_max_us 7784, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 16292898, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15214374, handoff_in 15274738, handoff_dropped 48, unowned 34, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 48, drop_owner_age_max_us 8207, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 16009816, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 15238012, handoff_in 15007933, handoff_dropped 11, unowned 74, rx_only_frames 0, ring_high_water 2074, dropped_owner_idle 11, drop_owner_age_max_us 5213, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 248018: both: ceiling 6279650 session sides of 18 KiB (budget 110384 MiB of 126446 MiB available); --memory-limit SIZE or off changes it | ceiling 6279650 session sides of 18 KiB (budget 110384 MiB of 126446 MiB available), peak live 968242, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12706 probes, least available 91755 MiB, process grew 34580 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 248018 | 968,242 | 126,446 | 91,755 | 36.7 | 0 | no |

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

- af_xdp session_rate 248018: load 23.36, guest CPU busy 84.8%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
