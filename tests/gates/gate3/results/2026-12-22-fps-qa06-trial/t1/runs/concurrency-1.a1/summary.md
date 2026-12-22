# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures; concurrency: it must also be held, see below). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | 2,000,000 (top of ladder) | n/a | 2,000,000 | n/a | 100.0% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 2,000,000 to 2,000,000 | 2,000,000 | none | n/a | NO | YES |

## Concurrency: opening and holding

A concurrency level opens at 100,000 sessions a second, the T1 figure for new sessions: its ramp is the larger of --ramp and the level over that rate, rounded up to a whole second (--concurrency-open-rate sets the rate, 0 keeps --ramp; another rate is diagnostic). A level counts as held when the server side holds at least 99.9% of it in every snapshot of the steady phase after its first 2 s (half a second is allowed for the clock of the snapshots), and the client was not behind its ramp. A level is marked offer bound when, at its first snapshot of the steady phase, the client had started less than 97% of what its ramp asked one snapshot interval (1 s) earlier, level x (ramp - 1) / ramp, because a line can be one interval old; the share in the table is of the level.

| Backend | Level | Ramp (s) | Open rate | Lowest held on the server side | Seconds to held | Started at the end of the ramp | Passed |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 2e+06 | 20 | 100,000 | 2,000,000 | 21 | 100.0% | yes |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 2,000,000 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 2e+06, all lanes: handoff_out 22710224, handoff_in 22710224, handoff_dropped 0, unowned 1075, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - concurrency 2e+06 by lane: lane 0: tcp_frames 1514167, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419211, handoff_in 1419464, handoff_dropped 0, unowned 361, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 1514478, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419394, handoff_in 1419920, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 97, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 1512892, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419521, handoff_in 1418504, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 101, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 1514282, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419553, handoff_in 1419811, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 160, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 1514456, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1420168, handoff_in 1419830, handoff_dropped 0, unowned 24, rx_only_frames 0, ring_high_water 67, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 1514033, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1420046, handoff_in 1419376, handoff_dropped 0, unowned 67, rx_only_frames 0, ring_high_water 77, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 1514349, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419875, handoff_in 1419602, handoff_dropped 0, unowned 72, rx_only_frames 0, ring_high_water 86, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 1514134, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419872, handoff_in 1419670, handoff_dropped 0, unowned 74, rx_only_frames 0, ring_high_water 77, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 1513327, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419046, handoff_in 1418916, handoff_dropped 0, unowned 73, rx_only_frames 0, ring_high_water 76, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 1513737, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1418711, handoff_in 1419383, handoff_dropped 0, unowned 70, rx_only_frames 0, ring_high_water 96, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 1513399, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419013, handoff_in 1419085, handoff_dropped 0, unowned 34, rx_only_frames 0, ring_high_water 99, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 1514020, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1418612, handoff_in 1419535, handoff_dropped 0, unowned 42, rx_only_frames 0, ring_high_water 214, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 1513584, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419618, handoff_in 1419323, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 180, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 1514081, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419176, handoff_in 1419516, handoff_dropped 0, unowned 42, rx_only_frames 0, ring_high_water 114, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 1513598, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419296, handoff_in 1419182, handoff_dropped 0, unowned 42, rx_only_frames 0, ring_high_water 67, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 1513406, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1419112, handoff_in 1419107, handoff_dropped 0, unowned 52, rx_only_frames 0, ring_high_water 69, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 2e+06: both: ceiling 6277407 session sides of 18 KiB (budget 110345 MiB of 126401 MiB available); --memory-limit SIZE or off changes it | ceiling 6277407 session sides of 18 KiB (budget 110345 MiB of 126401 MiB available), peak live 4000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 10005 probes, least available 66428 MiB, process grew 59755 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 2e+06 | 4,000,000 | 126,401 | 66,428 | 15.4 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 15.4 KiB per side (concurrency 2e+06, 4,000,000 live sides) they hold 59 GiB, and the guard at its default needs about 67 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 2e+06: load 10.58, guest CPU busy 27.0%, steal 0.1%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
