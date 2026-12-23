# QA-06 benchmark summary

Host: <cpu model removed>, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures; concurrency: it must also be held, see below). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 10.19 | n/a | 10.00 | n/a | 101.9% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 10.19 to 10.19 | 16 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 10.19 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 13517525, handoff_in 13517525, handoff_dropped 0, unowned 602, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 256, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 939890, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 899116, handoff_in 889738, handoff_dropped 0, unowned 141, rx_only_frames 0, ring_high_water 143, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 770044, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 890020, handoff_in 706601, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 117, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 1282021, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 868297, handoff_in 1193921, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 166, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 764180, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 913127, handoff_in 717140, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 140, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 992815, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 825174, handoff_in 919073, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 208, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 960937, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 850440, handoff_in 910884, handoff_dropped 0, unowned 3, rx_only_frames 0, ring_high_water 167, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 804634, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 853354, handoff_in 758843, handoff_dropped 0, unowned 14, rx_only_frames 0, ring_high_water 145, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 807110, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 850391, handoff_in 755726, handoff_dropped 0, unowned 76, rx_only_frames 0, ring_high_water 144, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 836320, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 841619, handoff_in 785113, handoff_dropped 0, unowned 16, rx_only_frames 0, ring_high_water 152, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 1009482, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 811036, handoff_in 941432, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 143, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 776374, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 856693, handoff_in 723463, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 192, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 776430, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 853133, handoff_in 712704, handoff_dropped 0, unowned 240, rx_only_frames 0, ring_high_water 256, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 1242976, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 763622, handoff_in 1157447, handoff_dropped 0, unowned 70, rx_only_frames 0, ring_high_water 209, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 761771, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 809922, handoff_in 716972, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 153, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 866111, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 815508, handoff_in 815082, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 156, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 872112, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 816073, handoff_in 813386, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 153, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp throughput 16: both: ceiling 6279626 session sides of 18 KiB (budget 110384 MiB of 126445 MiB available); --memory-limit SIZE or off changes it | ceiling 6279626 session sides of 18 KiB (budget 110384 MiB of 126445 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1488 probes, least available 126324 MiB, process grew 153 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

- No session_rate or concurrency level in this run.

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

- af_xdp throughput 16: load 3.81, guest CPU busy 35.8%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
