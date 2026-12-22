# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | not run | 124,078 (top of ladder) | n/a | 100,000 | n/a | 124.1% |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | af_xdp | 1 | 124,078 to 124,078 | 124,000 | none | n/a | NO | YES |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 124000 | 7,750,000 | 100.0% | no |

No level is offer bound.

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | not run | 124,078 |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 124000, all lanes: handoff_out 65815699, handoff_in 65815699, handoff_dropped 0, unowned 738, rx_only_frames 0, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 124000 by lane: lane 0: tcp_frames 4379073, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4114620, handoff_in 4105530, handoff_dropped 0, unowned 266, rx_only_frames 0, ring_high_water 68, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 4388514, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4113851, handoff_in 4114164, handoff_dropped 0, unowned 28, rx_only_frames 0, ring_high_water 55, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 4383928, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4113851, handoff_in 4109818, handoff_dropped 0, unowned 28, rx_only_frames 0, ring_high_water 49, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 4387775, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4113426, handoff_in 4113323, handoff_dropped 0, unowned 21, rx_only_frames 0, ring_high_water 49, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 4380139, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4113286, handoff_in 4106145, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 46, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 4393805, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4112177, handoff_in 4119467, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 4391527, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4112663, handoff_in 4117299, handoff_dropped 0, unowned 48, rx_only_frames 0, ring_high_water 57, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 4399497, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4111668, handoff_in 4124330, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 72, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 8: tcp_frames 4380864, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4115386, handoff_in 4107221, handoff_dropped 0, unowned 44, rx_only_frames 0, ring_high_water 64, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 9: tcp_frames 4395002, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4114003, handoff_in 4120080, handoff_dropped 0, unowned 43, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 10: tcp_frames 4384190, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4114342, handoff_in 4110058, handoff_dropped 0, unowned 34, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 11: tcp_frames 4382246, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4114558, handoff_in 4108217, handoff_dropped 0, unowned 38, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 12: tcp_frames 4398691, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4112404, handoff_in 4123588, handoff_dropped 0, unowned 18, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 13: tcp_frames 4378630, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4114035, handoff_in 4105060, handoff_dropped 0, unowned 30, rx_only_frames 0, ring_high_water 65, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 14: tcp_frames 4389023, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4112994, handoff_in 4114836, handoff_dropped 0, unowned 8, rx_only_frames 0, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 15: tcp_frames 4391272, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 4112435, handoff_in 4116563, handoff_dropped 0, unowned 40, rx_only_frames 0, ring_high_water 57, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `enp8s0np0`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)
- af_xdp, port server0 on `enp9s0np1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15, receive only none)

## Memory guard

- af_xdp session_rate 124000: both: ceiling 6279201 session sides of 18 KiB (budget 110376 MiB of 126437 MiB available); --memory-limit SIZE or off changes it | ceiling 6279201 session sides of 18 KiB (budget 110376 MiB of 126437 MiB available), peak live 554, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6382 probes, least available 126378 MiB, process grew 158 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 124000 | 554 | 126,437 | 126,378 | 109.1 | 0 | no |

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

- af_xdp session_rate 124000: load 24.88, guest CPU busy 90.4%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
