# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 49,009 (top of ladder) | n/a | 100,000 | n/a | 49.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 49,009 to 49,009 | 48,716 | none | n/a | NO | YES |

## Rows with one worker

Each runs on a ladder of its own.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | Kernel range | AF_XDP range |
|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 53,165 (top of ladder) | n/a | not run | 53,165 to 53,165 |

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
| session_rate | not run | 49,009 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 48716, all lanes: handoff_out 5260674, handoff_in 5260674, handoff_dropped 0, unowned 210, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 20, drop_owner_age_max_us 0
  - session_rate 48716 by lane: lane 0: tcp_frames 349833, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328709, handoff_in 327930, handoff_dropped 0, unowned 54, rx_only_frames 0, ring_high_water 15, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 348203, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328773, handoff_in 326540, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 20, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 349082, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328891, handoff_in 327169, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 352553, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328550, handoff_in 330520, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 347173, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328896, handoff_in 325443, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 351016, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328712, handoff_in 329127, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 20, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 353815, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328417, handoff_in 331619, handoff_dropped 0, unowned 22, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 353543, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328582, handoff_in 331490, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 17, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 348209, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 329215, handoff_in 326480, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 349926, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328951, handoff_in 328052, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 349637, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328936, handoff_in 327735, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 350967, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328715, handoff_in 329086, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 19, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 353674, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328677, handoff_in 331598, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 350544, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328848, handoff_in 328570, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 16, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 353163, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328849, handoff_in 331163, handoff_dropped 0, unowned 26, rx_only_frames 0, ring_high_water 18, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 350046, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 328953, handoff_in 328152, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 19, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 48716 (one_worker), all lanes: handoff_out 0, handoff_in 0, handoff_dropped 0, unowned 132, rx_only_frames 5120340, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 0, drop_owner_age_max_us 0
  - session_rate 48716 (one_worker) by lane: lane 0: tcp_frames 5460586, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 0, handoff_in 0, handoff_dropped 0, unowned 132, rx_only_frames 5120340, ring_high_water 0, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0, receive only 1:zerocopy,2:zerocopy,3:zerocopy,4:zerocopy,5:zerocopy,6:zerocopy,7:zerocopy,8:zerocopy,9:zerocopy,10:zerocopy,11:zerocopy,12:zerocopy,13:zerocopy,14:zerocopy,15:zerocopy)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0, receive only 1:zerocopy,2:zerocopy,3:zerocopy,4:zerocopy,5:zerocopy,6:zerocopy,7:zerocopy,8:zerocopy,9:zerocopy,10:zerocopy,11:zerocopy,12:zerocopy,13:zerocopy,14:zerocopy,15:zerocopy)

## Memory guard

- af_xdp session_rate 48716: both: ceiling 6274234 session sides of 18 KiB (budget 110289 MiB of 126337 MiB available); --memory-limit SIZE or off changes it | ceiling 6274234 session sides of 18 KiB (budget 110289 MiB of 126337 MiB available), peak live 148, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1487 probes, least available 126327 MiB, process grew 79 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 48716 one_worker: both: ceiling 6283843 session sides of 18 KiB (budget 110458 MiB of 126530 MiB available); --memory-limit SIZE or off changes it | ceiling 6283843 session sides of 18 KiB (budget 110458 MiB of 126530 MiB available), peak live 1731, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1486 probes, least available 126516 MiB, process grew 61 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 48716 | 148 | 126,337 | 126,327 | 69.2 | 0 | no |
| af_xdp | session_rate 48716 one_worker | 1,731 | 126,530 | 126,516 | 8.3 | 0 | no |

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

- af_xdp session_rate 48716: load 15.86, guest CPU busy 56.2%, steal 0.0%, passed True
- af_xdp session_rate 48716 one_worker: load 12.78, guest CPU busy 9.5%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
