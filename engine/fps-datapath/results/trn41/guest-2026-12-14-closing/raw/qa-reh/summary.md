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

- kernel: **no level held in its hold runs** (tried 100,000), so it has no session rate verdict.
- af_xdp: **held 100,000 sessions/s** in 4 run(s) (20 s, 20 s, 20 s, 120 s; achieved 100,041 over its steady seconds), after 1 level(s) tried.

| Backend | Level | Attempt | Run | Seconds | Achieved | Failed ratio | Seconds below 90% | Longest row | Hub resets at a full queue | SYNs dropped at a full backlog | Started of planned | Held |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| kernel | 100,000 | 1 | 1 | 20 | 99,876 | 0.0 | 7 | 2 | n/a | n/a | 100.1% | yes |
| kernel | 100,000 | 1 | 2 | 20 | 101,723 | 0.0 | 7 | 1 | n/a | n/a | 100.1% | yes |
| kernel | 100,000 | 1 | 3 | 20 | 99,877 | 0.0 | 4 | 1 | n/a | n/a | 100.1% | yes |
| kernel | 100,000 | 1 | 4 | 120 | 81,207 | 0.17507285657777835 | 66 | 19 | n/a | n/a | 98.4% | NO: 19 seconds in a row of the steady phase completed below 90% of the offered rate on the server side |
| af_xdp | 100,000 | 1 | 1 | 20 | 100,069 | 0.0 | 0 | 0 | 0 | 0 | 100.1% | yes |
| af_xdp | 100,000 | 1 | 2 | 20 | 100,094 | 0.0 | 0 | 0 | 0 | 0 | 100.1% | yes |
| af_xdp | 100,000 | 1 | 3 | 20 | 100,076 | 0.0 | 0 | 0 | 0 | 0 | 100.1% | yes |
| af_xdp | 100,000 | 1 | 4 | 120 | 100,023 | 0.0 | 0 | 0 | 0 | 0 | 100.0% | yes |

## Overload step

The level for 30 s, 1.25 times the level for 2 s, and the level for 60 s more, as phases of the plan. The run returns when every second from 15 s after the end of the step to the end of the load completes at least 90% of the level on the server side, and no guard refuses a session.

- af_xdp 100,000: **returned**, 44 seconds checked, seconds below 90% at none s after the step, least share 99.3%, hub resets at a full queue 0, SYNs dropped at a full backlog 0

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| kernel | session_rate 100000 steady | 2,250,000 | 100.1% | no |
| kernel | session_rate 100000 steady | 2,250,000 | 100.1% | no |
| kernel | session_rate 100000 steady | 2,250,000 | 100.1% | no |
| kernel | session_rate 100000 steady | 12,250,000 | 98.4% | no |
| af_xdp | session_rate 100000 steady | 2,250,000 | 100.1% | no |
| af_xdp | session_rate 100000 steady | 2,250,000 | 100.1% | no |
| af_xdp | session_rate 100000 steady | 2,250,000 | 100.1% | no |
| af_xdp | session_rate 100000 steady | 12,250,000 | 100.0% | no |
| af_xdp | session_rate 100000 overload | 9,500,000 | 100.1% | no |

No level is offer bound.

Targets quoted from:


The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|

## Failed sessions

- kernel session_rate 100000 steady: {'unexpected_reset': 2109876}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 100000 (steady), all lanes: handoff_out 17750650, handoff_in 17750650, handoff_dropped 0, unowned 6, rx_only_frames 10130876, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 (steady) by lane: lane 0: tcp_frames 2556387, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2219732, handoff_in 2214285, handoff_dropped 0, unowned 0, rx_only_frames 1263559, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 2563521, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2215147, handoff_in 2220926, handoff_dropped 0, unowned 2, rx_only_frames 1265578, ring_high_water 85, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2564934, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2222828, handoff_in 2219325, handoff_dropped 0, unowned 0, rx_only_frames 1264091, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 2567618, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2218118, handoff_in 2225199, handoff_dropped 0, unowned 0, rx_only_frames 1266060, ring_high_water 61, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2557106, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2212204, handoff_in 2214592, handoff_dropped 0, unowned 2, rx_only_frames 1257854, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2561232, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2223106, handoff_in 2215709, handoff_dropped 0, unowned 0, rx_only_frames 1272447, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 2562408, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2217809, handoff_in 2219115, handoff_dropped 0, unowned 0, rx_only_frames 1268233, ring_high_water 56, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2567377, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2221706, handoff_in 2221499, handoff_dropped 0, unowned 2, rx_only_frames 1273054, ring_high_water 60, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 100000 (steady), all lanes: handoff_out 17787306, handoff_in 17787306, handoff_dropped 0, unowned 4, rx_only_frames 10152335, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 (steady) by lane: lane 0: tcp_frames 2556646, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2224416, handoff_in 2218196, handoff_dropped 0, unowned 0, rx_only_frames 1266169, ring_high_water 129, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 2564076, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2220968, handoff_in 2225556, handoff_dropped 0, unowned 2, rx_only_frames 1269152, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2564314, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2228115, handoff_in 2222424, handoff_dropped 0, unowned 0, rx_only_frames 1267143, ring_high_water 87, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 2568865, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2221343, handoff_in 2230290, handoff_dropped 0, unowned 0, rx_only_frames 1267614, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2561046, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2216024, handoff_in 2220921, handoff_dropped 0, unowned 0, rx_only_frames 1260200, ring_high_water 85, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2561617, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2227295, handoff_in 2219827, handoff_dropped 0, unowned 0, rx_only_frames 1274926, ring_high_water 98, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 2564225, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2222580, handoff_in 2224827, handoff_dropped 0, unowned 0, rx_only_frames 1271060, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2568847, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2226565, handoff_in 2225265, handoff_dropped 0, unowned 2, rx_only_frames 1276071, ring_high_water 66, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 100000 (steady), all lanes: handoff_out 17744697, handoff_in 17744697, handoff_dropped 0, unowned 4, rx_only_frames 10127564, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 (steady) by lane: lane 0: tcp_frames 2552672, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2219825, handoff_in 2212090, handoff_dropped 0, unowned 0, rx_only_frames 1262975, ring_high_water 50, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 2563431, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2215604, handoff_in 2220615, handoff_dropped 0, unowned 2, rx_only_frames 1266087, ring_high_water 67, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 2562236, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2222055, handoff_in 2216923, handoff_dropped 0, unowned 0, rx_only_frames 1263515, ring_high_water 54, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 2567093, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2216450, handoff_in 2224743, handoff_dropped 0, unowned 0, rx_only_frames 1264801, ring_high_water 57, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 2556760, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2211142, handoff_in 2213342, handoff_dropped 0, unowned 0, rx_only_frames 1257664, ring_high_water 61, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 2562139, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2221873, handoff_in 2215973, handoff_dropped 0, unowned 0, rx_only_frames 1271855, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 2564903, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2216494, handoff_in 2221259, handoff_dropped 0, unowned 0, rx_only_frames 1267785, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 2566558, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 2221254, handoff_in 2219752, handoff_dropped 0, unowned 2, rx_only_frames 1272882, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 100000 (steady), all lanes: handoff_out 96474660, handoff_in 96474660, handoff_dropped 0, unowned 4, rx_only_frames 55129127, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 (steady) by lane: lane 0: tcp_frames 13914404, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12048824, handoff_in 12065838, handoff_dropped 0, unowned 0, rx_only_frames 6875384, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 13901447, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12077674, handoff_in 12054616, handoff_dropped 0, unowned 2, rx_only_frames 6903377, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 13911058, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12076686, handoff_in 12054506, handoff_dropped 0, unowned 0, rx_only_frames 6893127, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 13911536, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12064080, handoff_in 12072524, handoff_dropped 0, unowned 0, rx_only_frames 6892020, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 13910837, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12022404, handoff_in 12063819, handoff_dropped 0, unowned 0, rx_only_frames 6862208, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 13904044, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12048364, handoff_in 12052366, handoff_dropped 0, unowned 0, rx_only_frames 6896938, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 13912804, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12062303, handoff_in 12062189, handoff_dropped 0, unowned 0, rx_only_frames 6898946, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 13902798, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 12074325, handoff_in 12048802, handoff_dropped 0, unowned 2, rx_only_frames 6907127, ring_high_water 66, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 100000 (overload), all lanes: handoff_out 74842971, handoff_in 74842971, handoff_dropped 0, unowned 4, rx_only_frames 42760751, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 100000 (overload) by lane: lane 0: tcp_frames 10793743, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9348641, handoff_in 9357554, handoff_dropped 0, unowned 0, rx_only_frames 5334173, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 10780947, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9364933, handoff_in 9347928, handoff_dropped 0, unowned 2, rx_only_frames 5352031, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 10795912, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9365841, handoff_in 9353414, handoff_dropped 0, unowned 0, rx_only_frames 5345356, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 10801960, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9358283, handoff_in 9371228, handoff_dropped 0, unowned 0, rx_only_frames 5343923, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 10794210, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9325339, handoff_in 9359143, handoff_dropped 0, unowned 0, rx_only_frames 5322017, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 10788337, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9351677, handoff_in 9347214, handoff_dropped 0, unowned 0, rx_only_frames 5352350, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 10795160, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9359772, handoff_in 9354810, handoff_dropped 0, unowned 0, rx_only_frames 5348008, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 10796894, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 9368485, handoff_in 9351680, handoff_dropped 0, unowned 2, rx_only_frames 5362893, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- kernel session_rate 100000 steady: server: ceiling 280031 session sides of 20 KiB (budget 5469 MiB of 14926 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 280031 session sides of 20 KiB (budget 5469 MiB of 14926 MiB available), peak live 467, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6376 probes, least available 14916 MiB, process grew 28 MiB at most, refusals waiting 0 at most; client: ceiling 279995 session sides of 20 KiB (budget 5468 MiB of 14924 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 279995 session sides of 20 KiB (budget 5468 MiB of 14924 MiB available), peak live 453, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2461 probes, least available 14916 MiB, process grew 29 MiB at most, refusals waiting 0 at most
- kernel session_rate 100000 steady: server: ceiling 284874 session sides of 20 KiB (budget 5563 MiB of 15178 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284874 session sides of 20 KiB (budget 5563 MiB of 15178 MiB available), peak live 1337, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6384 probes, least available 14942 MiB, process grew 105 MiB at most, refusals waiting 0 at most; client: ceiling 284857 session sides of 20 KiB (budget 5563 MiB of 15177 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284857 session sides of 20 KiB (budget 5563 MiB of 15177 MiB available), peak live 1287, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2457 probes, least available 14942 MiB, process grew 89 MiB at most, refusals waiting 0 at most
- kernel session_rate 100000 steady: server: ceiling 284536 session sides of 20 KiB (budget 5557 MiB of 15160 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284536 session sides of 20 KiB (budget 5557 MiB of 15160 MiB available), peak live 2949, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6374 probes, least available 15051 MiB, process grew 59 MiB at most, refusals waiting 0 at most; client: ceiling 284527 session sides of 20 KiB (budget 5557 MiB of 15160 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284527 session sides of 20 KiB (budget 5557 MiB of 15160 MiB available), peak live 2116, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2459 probes, least available 15051 MiB, process grew 58 MiB at most, refusals waiting 0 at most
- kernel session_rate 100000 steady: server: ceiling 284520 session sides of 20 KiB (budget 5557 MiB of 15160 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284520 session sides of 20 KiB (budget 5557 MiB of 15160 MiB available), peak live 197030, refused 2109876 (ceiling 0, memory pressure 0, process memory 2109876, of them accepts 2109876, never started 0, held back by the open loop cap 0), 16136 probes, least available 2277 MiB, process grew 5561 MiB at most, refusals waiting 0 at most | refused 2109876 session sides (2109876 because the process grew by its budget of 5557 MiB), so the verdict is fail whatever the criteria say; client: ceiling 284481 session sides of 20 KiB (budget 5556 MiB of 15158 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284481 session sides of 20 KiB (budget 5556 MiB of 15158 MiB available), peak live 196982, refused 200899 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 200899), 12205 probes, least available 2271 MiB, process grew 5295 MiB at most, refusals waiting 0 at most | refused 200899 session sides (200899 starts that the open loop cap held back), so the verdict is fail whatever the criteria say
- af_xdp session_rate 100000 steady: both: ceiling 718788 session sides of 18 KiB (budget 12634 MiB of 14732 MiB available); --memory-limit SIZE or off changes it | ceiling 718788 session sides of 18 KiB (budget 12634 MiB of 14732 MiB available), peak live 816, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2458 probes, least available 14672 MiB, process grew 91 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 100000 steady: both: ceiling 719116 session sides of 18 KiB (budget 12640 MiB of 14739 MiB available); --memory-limit SIZE or off changes it | ceiling 719116 session sides of 18 KiB (budget 12640 MiB of 14739 MiB available), peak live 1185, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2458 probes, least available 14658 MiB, process grew 104 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 100000 steady: both: ceiling 718914 session sides of 18 KiB (budget 12637 MiB of 14735 MiB available); --memory-limit SIZE or off changes it | ceiling 718914 session sides of 18 KiB (budget 12637 MiB of 14735 MiB available), peak live 465, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2459 probes, least available 14673 MiB, process grew 86 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 100000 steady: both: ceiling 719190 session sides of 18 KiB (budget 12642 MiB of 14740 MiB available); --memory-limit SIZE or off changes it | ceiling 719190 session sides of 18 KiB (budget 12642 MiB of 14740 MiB available), peak live 725, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12270 probes, least available 14679 MiB, process grew 91 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 100000 overload: both: ceiling 719576 session sides of 18 KiB (budget 12648 MiB of 14748 MiB available); --memory-limit SIZE or off changes it | ceiling 719576 session sides of 18 KiB (budget 12648 MiB of 14748 MiB available), peak live 1008, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 9524 probes, least available 14660 MiB, process grew 102 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| kernel | session_rate 100000 steady | 920 | 14,926 | 14,916 | 11.1 | 0 | no |
| kernel | session_rate 100000 steady | 2,624 | 15,178 | 14,942 | 92.1 | 0 | no |
| kernel | session_rate 100000 steady | 5,065 | 15,160 | 15,051 | 22.0 | 0 | no |
| kernel | session_rate 100000 steady | 394,012 | 15,160 | 2,271 | 33.5 | 2,310,775 | memory bound |
| af_xdp | session_rate 100000 steady | 816 | 14,732 | 14,672 | 75.3 | 0 | no |
| af_xdp | session_rate 100000 steady | 1,185 | 14,739 | 14,658 | 70.0 | 0 | no |
| af_xdp | session_rate 100000 steady | 465 | 14,735 | 14,673 | 136.5 | 0 | no |
| af_xdp | session_rate 100000 steady | 725 | 14,740 | 14,679 | 86.2 | 0 | no |
| af_xdp | session_rate 100000 overload | 1,008 | 14,748 | 14,660 | 89.4 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- No concurrency level with a guard figure, so no cost per side is measured.

## Sysctls of the client and the server namespace

- kernel fs.nr_open: client 2147483584 (same)
- kernel net.core.rmem_max: client 4194304 (same)
- kernel net.core.somaxconn: client 4096 (same)
- kernel net.core.wmem_max: client 4194304 (same)
- kernel net.ipv4.ip_local_port_range: client 32768 60999 (same)
- kernel net.ipv4.tcp_congestion_control: client cubic (same)
- kernel net.ipv4.tcp_max_syn_backlog: client 1024 (same)
- kernel net.ipv4.tcp_max_tw_buckets: client 65536 (same)
- kernel net.ipv4.tcp_syncookies: client 1 (same)
- kernel net.ipv4.tcp_tw_reuse: client 2 (same)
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

- kernel, client port `eth1`: driver virtio_net, MTU 1500, channels combined 8 of 16
- kernel, server port `eth2`: driver virtio_net, MTU 1500, channels combined 8 of 16
  - neighbor limits of the initial namespace during the run: gc_thresh1 128 to 8192, gc_thresh2 512 to 32768, gc_thresh3 1024 to 65536
- af_xdp, client port `eth1`: driver virtio_net, MTU 1500, channels combined 8 of 16
- af_xdp, server port `eth2`: driver virtio_net, MTU 1500, channels combined 8 of 16
  - agent bound port client0 on `eth1`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE
  - agent bound port server0 on `eth2`: attach native, queues 8 (0 zero copy), xdp_driver_mode XDP_MODE_NATIVE

## Load of the host during the runs

- kernel session_rate 100000 steady: load 2.44, guest CPU busy 26.6%, steal 0.1%, passed True
- kernel session_rate 100000 steady: load 2.49, guest CPU busy 27.0%, steal 0.1%, passed True
- kernel session_rate 100000 steady: load 2.39, guest CPU busy 26.9%, steal 0.1%, passed True
- kernel session_rate 100000 steady: load 5.59, guest CPU busy 63.7%, steal 0.0%, passed False
- af_xdp session_rate 100000 steady: load 8.17, guest CPU busy 82.2%, steal 0.0%, passed True
- af_xdp session_rate 100000 steady: load 9.6, guest CPU busy 82.7%, steal 0.0%, passed True
- af_xdp session_rate 100000 steady: load 10.4, guest CPU busy 82.3%, steal 0.0%, passed True
- af_xdp session_rate 100000 steady: load 12.49, guest CPU busy 87.8%, steal 0.0%, passed True
- af_xdp session_rate 100000 overload: load 12.9, guest CPU busy 87.2%, steal 0.0%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
