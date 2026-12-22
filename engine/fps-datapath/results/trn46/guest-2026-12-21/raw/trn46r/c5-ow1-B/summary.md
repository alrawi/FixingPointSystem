# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 47,541 (top of ladder) | n/a | 100,000 | n/a | 47.5% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 47,541 to 47,541 | 48,716 | none | n/a | NO | YES |

## Rows with one worker

Each runs on a ladder of its own.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | Kernel range | AF_XDP range |
|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 48,659 (top of ladder) | n/a | not run | 48,659 to 48,659 |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 48716 | 608,950 | 99.7% | no |
| af_xdp | session_rate 48716 one_worker | 608,950 | 99.9% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 47,541 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 48716, all lanes: handoff_out 5283438, handoff_in 5283438, handoff_dropped 0, unowned 181, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 21, drop_owner_age_max_us 0
  - session_rate 48716 by lane: lane 0: tcp_frames 351207, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330386, handoff_in 329245, handoff_dropped 0, unowned 67, rx_only_frames 0, ring_high_water 20, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 349792, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330208, handoff_in 327983, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 14, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 350504, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330181, handoff_in 328536, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 353803, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 329883, handoff_in 331663, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 19, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 348742, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330438, handoff_in 326920, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 21, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 352714, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330255, handoff_in 330753, handoff_dropped 0, unowned 5, rx_only_frames 0, ring_high_water 17, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 355179, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 329897, handoff_in 332842, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 355186, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330007, handoff_in 333022, handoff_dropped 0, unowned 11, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 349636, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330695, handoff_in 327806, handoff_dropped 0, unowned 23, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 351669, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330342, handoff_in 329656, handoff_dropped 0, unowned 5, rx_only_frames 0, ring_high_water 20, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 351207, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330459, handoff_in 329182, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 15, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 352622, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330237, handoff_in 330657, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 355380, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 329952, handoff_in 333170, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 19, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 351805, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330220, handoff_in 329736, handoff_dropped 0, unowned 13, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 354913, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330102, handoff_in 332809, handoff_dropped 0, unowned 3, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 351476, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 330176, handoff_in 329458, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 48716 (one_worker), all lanes: handoff_out 0, handoff_in 0, handoff_dropped 0, unowned 152, rx_only_frames 5122603, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 0, drop_owner_age_max_us 0
  - session_rate 48716 (one_worker) by lane: lane 0: tcp_frames 5462640, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 0, handoff_in 0, handoff_dropped 0, unowned 152, rx_only_frames 5122603, ring_high_water 0, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0, receive only 1:zerocopy,2:zerocopy,3:zerocopy,4:zerocopy,5:zerocopy,6:zerocopy,7:zerocopy,8:zerocopy,9:zerocopy,10:zerocopy,11:zerocopy,12:zerocopy,13:zerocopy,14:zerocopy,15:zerocopy)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0, receive only 1:zerocopy,2:zerocopy,3:zerocopy,4:zerocopy,5:zerocopy,6:zerocopy,7:zerocopy,8:zerocopy,9:zerocopy,10:zerocopy,11:zerocopy,12:zerocopy,13:zerocopy,14:zerocopy,15:zerocopy)

## Memory guard

- af_xdp session_rate 48716: both: ceiling 6281321 session sides of 18 KiB (budget 110413 MiB of 126479 MiB available); --memory-limit SIZE or off changes it | ceiling 6281321 session sides of 18 KiB (budget 110413 MiB of 126479 MiB available), peak live 132, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1487 probes, least available 126455 MiB, process grew 79 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 48716 one_worker: both: ceiling 6284879 session sides of 18 KiB (budget 110476 MiB of 126551 MiB available); --memory-limit SIZE or off changes it | ceiling 6284879 session sides of 18 KiB (budget 110476 MiB of 126551 MiB available), peak live 3218, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1490 probes, least available 126483 MiB, process grew 108 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 48716 | 132 | 126,479 | 126,455 | 186.2 | 0 | no |
| af_xdp | session_rate 48716 one_worker | 3,218 | 126,551 | 126,483 | 21.6 | 0 | no |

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
  - agent bound port client0 on `enp8s0np0`: attach native, queues 1 (1 zero copy), xdp_driver_mode XDP_MODE_ZERO_COPY
  - agent bound port server0 on `enp9s0np1`: attach native, queues 1 (1 zero copy), xdp_driver_mode XDP_MODE_ZERO_COPY

## Load of the host during the runs

- af_xdp session_rate 48716: load 13.63, guest CPU busy 55.4%, steal 0.0%, passed True
- af_xdp session_rate 48716 one_worker: load 10.98, guest CPU busy 9.2%, steal 0.1%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
