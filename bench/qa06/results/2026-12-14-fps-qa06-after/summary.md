# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-44-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|

## Hold runs at the compared session rate level

Each backend runs its compared session rate level in every planned hold run (three of 120 s and one of 600 s with the preset trn31) and stops a level at its first run that is not held. A run is not held when the server side completed below 90% of the offered rate in three seconds in a row of the steady phase (read from the snapshot files), or on AF_XDP when a stack second line counts a SYN dropped at a full backlog. The runner then steps down the measured levels.

- af_xdp: **no level held in its hold runs** (tried 154,000), so it has no session rate verdict.

| Backend | Level | Attempt | Run | Seconds | Achieved | Failed ratio | Seconds below 90% | Longest row | Hub resets at a full queue | SYNs dropped at a full backlog | Started of planned | Held |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| af_xdp | 154,000 | 1 | 1 | 1800 | 14,697 | 0.9035538221483616 | 1,653 | 1,592 | 1,142,040 | 18,284,693 | 99.6% | NO: 1592 seconds in a row of the steady phase completed below 90% of the offered rate on the server side; a stack second line counts 18284693 SYN(s) dropped at a full backlog (first at second 19) |

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 154000 steady | 277,585,000 | 99.6% | no |

No level is offer bound.

Targets quoted from:


The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|

## Failed sessions

- **af_xdp session_rate 154000 failed by connect_timeout**: 1878921 of 276525909 sessions (0.7%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 154000 steady: {'internal': 241608684, 'unexpected_reset': 6368437}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 154000 (steady), all lanes: handoff_out 250551739, handoff_in 250551739, handoff_dropped 0, unowned 5, rx_only_frames 142980684, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 154000 (steady) by lane: lane 0: tcp_frames 37281391, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 31249263, handoff_in 31736409, handoff_dropped 0, unowned 0, rx_only_frames 17856227, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 36531353, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 31341189, handoff_in 31084776, handoff_dropped 0, unowned 3, rx_only_frames 17882679, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 36784206, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 31355853, handoff_in 31312437, handoff_dropped 0, unowned 0, rx_only_frames 17903570, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 36721060, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 31327449, handoff_in 31224354, handoff_dropped 0, unowned 0, rx_only_frames 17842012, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 36946822, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 31281352, handoff_in 31464743, handoff_dropped 0, unowned 0, rx_only_frames 17854251, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 36329603, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 31377137, handoff_in 30954987, handoff_dropped 0, unowned 0, rx_only_frames 17877339, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 37354927, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 31256305, handoff_in 31765498, handoff_dropped 0, unowned 0, rx_only_frames 17894703, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 36444608, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 31363191, handoff_in 31008535, handoff_dropped 0, unowned 2, rx_only_frames 17869903, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 154000 steady: both: ceiling 720955 session sides of 18 KiB (budget 12673 MiB of 14776 MiB available); --memory-limit SIZE or off changes it | ceiling 720955 session sides of 18 KiB (budget 12673 MiB of 14776 MiB available), peak live 375119, refused 247918854 (ceiling 0, memory pressure 0, process memory 246835181, of them accepts 5226497, never started 0, held back by the open loop cap 1083673), 178753 probes, least available 2033 MiB, process grew 12684 MiB at most, refusals waiting 256 at most | refused 247918854 session sides (246835181 because the process grew by its budget of 12673 MiB, 1083673 starts that the open loop cap held back), so the verdict is fail whatever the criteria say

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 154000 steady | 375,119 | 14,776 | 2,033 | 34.8 | 247,918,854 | memory bound |

## Memory for tier T1 (2,000,000 held sessions)

- No concurrency level with a guard figure, so no cost per side is measured.

## Sysctls of the client and the server namespace

- af_xdp fs.nr_open: client 2147483584 (same)
- af_xdp net.core.rmem_max: client 4194304 (same)
- af_xdp net.core.somaxconn: client 4096 (same)
- af_xdp net.core.wmem_max: client 4194304 (same)
- af_xdp net.ipv4.ip_local_port_range: client 32768 60999 (same)
- af_xdp net.ipv4.tcp_congestion_control: client cubic (same)
- af_xdp net.ipv4.tcp_max_syn_backlog: client 1024 (same)
- af_xdp net.ipv4.tcp_max_tw_buckets: client 65536 (same)
- af_xdp net.ipv4.tcp_syncookies: client 1 (same)
- af_xdp net.ipv4.tcp_tw_reuse: client 2 (same)

## Ports and bound XDP mode

- af_xdp, client port `eth1`: driver virtio_net, MTU 1500, channels combined 8 of 16
- af_xdp, server port `eth2`: driver virtio_net, MTU 1500, channels combined 8 of 16
  - agent bound port client0 on `eth1`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE
  - agent bound port server0 on `eth2`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE

## Load of the host during the runs

- af_xdp session_rate 154000 steady: load 0.67, guest CPU busy 18.6%, steal 0.1%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
