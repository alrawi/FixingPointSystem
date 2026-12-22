# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | not run | 484,000 (top of ladder) | n/a | 2,000,000 | n/a | 24.2% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | af_xdp | 1 | 484,000 to 484,000 | 484,000 | none | n/a | NO | YES |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | not run | 484,000 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- concurrency 484000, all lanes: handoff_out 5456754, handoff_in 5456754, handoff_dropped 0, unowned 185, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 3985, drop_owner_age_max_us 0
  - concurrency 484000 by lane: lane 0: tcp_frames 363049, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 340931, handoff_in 340320, handoff_dropped 0, unowned 58, rx_only_frames 0, ring_high_water 287, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 363224, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 340777, handoff_in 340530, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 460, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 363581, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 340961, handoff_in 340873, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 1451, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 363081, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 340891, handoff_in 340390, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 293, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 363190, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 340897, handoff_in 340374, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 364, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 362962, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341124, handoff_in 340338, handoff_dropped 0, unowned 15, rx_only_frames 0, ring_high_water 180, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 363037, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 340910, handoff_in 340314, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 367, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 363855, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 340837, handoff_in 341085, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 1668, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 363459, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341149, handoff_in 340710, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 1419, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 364197, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 340969, handoff_in 341418, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 3150, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 365797, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341213, handoff_in 342987, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 1745, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 364339, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341132, handoff_in 341526, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 1210, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 363319, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341340, handoff_in 340659, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 2349, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 363357, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341180, handoff_in 340541, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 1592, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 365800, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341196, handoff_in 343049, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 2724, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 364384, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 341247, handoff_in 341640, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 3985, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp concurrency 484000: both: ceiling 6229667 session sides of 18 KiB (budget 109505 MiB of 125442 MiB available); --memory-limit SIZE or off changes it | ceiling 6229667 session sides of 18 KiB (budget 109505 MiB of 125442 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1629 probes, least available 111870 MiB, process grew 14540 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | concurrency 484000 | 968,000 | 125,442 | 111,870 | 14.4 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- af_xdp: 2,000,000 held sessions are 4,000,000 session sides. At the measured 14.4 KiB per side (concurrency 484000, 968,000 live sides) they hold 55 GiB, and the guard at its default needs about 63 GiB available to admit them (budget 7/8 of available less 256 MiB).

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

- af_xdp concurrency 484000: load 10.79, guest CPU busy 28.5%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
