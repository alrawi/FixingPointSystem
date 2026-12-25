# QA-06 benchmark summary

Host: x86_64, model removed, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

Agent of the af_xdp arm: x86_64 static musl, allocator jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms.

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures; concurrency: it must also be held, see below). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| throughput | Gbit/s | not run | 9.01 | n/a | 10.00 | n/a | 90.1% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| throughput | af_xdp | 1 | 9.01 to 9.01 | 16 | none | n/a | n/a | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| throughput | not run | 9.01 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- throughput 16, all lanes: handoff_out 11915513, handoff_in 11915513, handoff_dropped 0, unowned 139, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 320, drop_owner_age_max_us 0
  - throughput 16 by lane: lane 0: tcp_frames 955757, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 803502, handoff_in 905237, handoff_dropped 0, unowned 54, rx_only_frames 0, ring_high_water 233, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 809083, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 800435, handoff_in 738985, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 192, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 960746, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 782300, handoff_in 891526, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 219, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 850295, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 815035, handoff_in 798251, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 206, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 805303, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 742505, handoff_in 737627, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 320, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 785458, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 761423, handoff_in 742295, handoff_dropped 0, unowned 5, rx_only_frames 0, ring_high_water 279, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 758557, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 754389, handoff_in 715225, handoff_dropped 0, unowned 12, rx_only_frames 0, ring_high_water 187, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 674989, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 746145, handoff_in 628525, handoff_dropped 0, unowned 4, rx_only_frames 0, ring_high_water 202, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 720468, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 721465, handoff_in 673852, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 256, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 834337, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 726988, handoff_in 781051, handoff_dropped 0, unowned 6, rx_only_frames 0, ring_high_water 255, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 760615, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 744414, handoff_in 709780, handoff_dropped 0, unowned 10, rx_only_frames 0, ring_high_water 301, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 734895, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 739951, handoff_in 675806, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 240, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 771872, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 690327, handoff_in 719817, handoff_dropped 0, unowned 0, rx_only_frames 0, ring_high_water 161, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 774708, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 691366, handoff_in 729366, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 182, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 854256, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 698099, handoff_in 803436, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 320, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 712311, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 697169, handoff_in 664734, handoff_dropped 0, unowned 2, rx_only_frames 0, ring_high_water 285, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp throughput 16: both: ceiling 6278643 session sides of 18 KiB (budget 110366 MiB of 126426 MiB available); --memory-limit SIZE or off changes it | ceiling 6278643 session sides of 18 KiB (budget 110366 MiB of 126426 MiB available), peak live 33, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 1484 probes, least available 126274 MiB, process grew 210 MiB at most, refusals waiting 0 at most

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

- af_xdp throughput 16: load 1.56, guest CPU busy 35.0%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
