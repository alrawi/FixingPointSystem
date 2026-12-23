# QA-06 benchmark summary

Host: <cpu model removed>, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

Agent of the af_xdp arm: x86_64 static musl, allocator jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms.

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

- concurrency 2e+06, all lanes: handoff_out 22787077, handoff_in 22787077, handoff_dropped 0, unowned 1050, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - concurrency 2e+06 by lane: lane 0: tcp_frames 1517962, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424128, handoff_in 1423062, handoff_dropped 0, unowned 366, rx_only_frames 0, ring_high_water 62, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 1518154, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424167, handoff_in 1423403, handoff_dropped 0, unowned 34, rx_only_frames 0, ring_high_water 131, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 1519280, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424289, handoff_in 1424534, handoff_dropped 0, unowned 60, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 1517202, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424594, handoff_in 1422580, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 149, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 1518825, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424612, handoff_in 1423949, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 106, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 1518290, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1425041, handoff_in 1423406, handoff_dropped 0, unowned 38, rx_only_frames 0, ring_high_water 121, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 1518471, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424790, handoff_in 1423534, handoff_dropped 0, unowned 74, rx_only_frames 0, ring_high_water 114, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 1518531, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424755, handoff_in 1423782, handoff_dropped 0, unowned 68, rx_only_frames 0, ring_high_water 151, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 1518925, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1423423, handoff_in 1424135, handoff_dropped 0, unowned 88, rx_only_frames 0, ring_high_water 186, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 1519779, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1423424, handoff_in 1425096, handoff_dropped 0, unowned 52, rx_only_frames 0, ring_high_water 133, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 1519573, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1423923, handoff_in 1424848, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 141, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 1520744, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1423409, handoff_in 1425832, handoff_dropped 0, unowned 50, rx_only_frames 0, ring_high_water 115, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 1519431, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424360, handoff_in 1424795, handoff_dropped 0, unowned 36, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 1520327, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424103, handoff_in 1425480, handoff_dropped 0, unowned 48, rx_only_frames 0, ring_high_water 134, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 1518119, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1424080, handoff_in 1423555, handoff_dropped 0, unowned 22, rx_only_frames 0, ring_high_water 123, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 1519737, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 1423979, handoff_in 1425086, handoff_dropped 0, unowned 42, rx_only_frames 0, ring_high_water 139, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 2e+06: both: ceiling 6267639 session sides of 18 KiB (budget 110173 MiB of 126204 MiB available); --memory-limit SIZE or off changes it | ceiling 6267639 session sides of 18 KiB (budget 110173 MiB of 126204 MiB available), peak live 4000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 9904 probes, least available 79267 MiB, process grew 46804 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 2e+06 | 4,000,000 | 126,204 | 79,267 | 12.0 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 12.0 KiB per side (concurrency 2e+06, 4,000,000 live sides) they hold 46 GiB, and the guard at its default needs about 53 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 2e+06: load 9.67, guest CPU busy 27.3%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
