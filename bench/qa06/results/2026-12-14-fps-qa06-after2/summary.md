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

- af_xdp: **held 140,000 sessions/s** in 5 run(s) (120 s, 120 s, 120 s, 600 s, 1800 s; achieved 140,011 over its steady seconds), after 1 level(s) tried.

| Backend | Level | Attempt | Run | Seconds | Achieved | Failed ratio | Seconds below 90% | Longest row | Hub resets at a full queue | SYNs dropped at a full backlog | Started of planned | Held |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| af_xdp | 140,000 | 1 | 1 | 120 | 140,022 | 0.0 | 0 | 0 | 0 | 0 | 100.0% | yes |
| af_xdp | 140,000 | 1 | 2 | 120 | 139,874 | 0.0 | 0 | 0 | 0 | 0 | 100.0% | yes |
| af_xdp | 140,000 | 1 | 3 | 120 | 140,020 | 0.0 | 0 | 0 | 0 | 0 | 100.0% | yes |
| af_xdp | 140,000 | 1 | 4 | 600 | 140,017 | 0.0 | 0 | 0 | 0 | 0 | 100.0% | yes |
| af_xdp | 140,000 | 1 | 5 | 1800 | 140,017 | 0.0 | 0 | 0 | 0 | 0 | 100.0% | yes |

## Overload step

The level for 30 s, 1.25 times the level for 2 s, and the level for 60 s more, as phases of the plan. The run returns when every second from 15 s after the end of the step to the end of the load completes at least 90% of the level on the server side, and no guard refuses a session.

- af_xdp 140,000: **DID NOT RETURN**, 44 seconds checked, seconds below 90% at 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51 s after the step, least share 9.3%, hub resets at a full queue 984,411, SYNs dropped at a full backlog 17,309,316, memory bound

## Offered load

The share of the planned sessions that the client started, for every level of an offered rate. A level below 97% is marked offer bound: the client could not offer it.

| Backend | Level | Planned sessions | Started of planned | Offer bound |
|---|---|---|---|---|
| af_xdp | session_rate 140000 steady | 17,150,000 | 100.0% | no |
| af_xdp | session_rate 140000 steady | 17,150,000 | 100.0% | no |
| af_xdp | session_rate 140000 steady | 17,150,000 | 100.0% | no |
| af_xdp | session_rate 140000 steady | 84,350,000 | 100.0% | no |
| af_xdp | session_rate 140000 steady | 252,350,000 | 100.0% | no |
| af_xdp | session_rate 140000 overload | 13,300,000 | 95.2% | OFFER BOUND |

Targets quoted from:


The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|

## Failed sessions

- **af_xdp session_rate 140000 failed by connect_timeout**: 1831295 of 12667352 sessions (14.5%). The SYN or its answer never arrived, so the numbers of this level measure a path that loses frames, not the speed of the backend.
- af_xdp session_rate 140000 overload: {'internal': 386377, 'unexpected_reset': 1312777}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- session_rate 140000 (steady), all lanes: handoff_out 135014084, handoff_in 135014084, handoff_dropped 0, unowned 6, rx_only_frames 77146582, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 140000 (steady) by lane: lane 0: tcp_frames 19417662, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16865324, handoff_in 16880633, handoff_dropped 0, unowned 1, rx_only_frames 9621914, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 19408833, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16900879, handoff_in 16873449, handoff_dropped 0, unowned 3, rx_only_frames 9661651, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 19410604, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16892772, handoff_in 16866951, handoff_dropped 0, unowned 0, rx_only_frames 9644253, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 19417188, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16884505, handoff_in 16895230, handoff_dropped 0, unowned 0, rx_only_frames 9642149, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 19429245, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16819151, handoff_in 16893858, handoff_dropped 0, unowned 0, rx_only_frames 9605038, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 19398186, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16866898, handoff_in 16861123, handoff_dropped 0, unowned 0, rx_only_frames 9653407, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 19415663, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16883795, handoff_in 16876845, handoff_dropped 0, unowned 0, rx_only_frames 9648287, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 19415105, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16900760, handoff_in 16865995, handoff_dropped 0, unowned 2, rx_only_frames 9669883, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 140000 (steady), all lanes: handoff_out 134940406, handoff_in 134940406, handoff_dropped 0, unowned 4, rx_only_frames 77105281, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 140000 (steady) by lane: lane 0: tcp_frames 19398903, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16857237, handoff_in 16864545, handoff_dropped 0, unowned 0, rx_only_frames 9616923, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 19391090, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16890810, handoff_in 16858308, handoff_dropped 0, unowned 2, rx_only_frames 9654459, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 19411038, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16882954, handoff_in 16865490, handoff_dropped 0, unowned 0, rx_only_frames 9638159, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 19405575, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16876033, handoff_in 16883298, handoff_dropped 0, unowned 0, rx_only_frames 9637701, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 19409918, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16812955, handoff_in 16877092, handoff_dropped 0, unowned 0, rx_only_frames 9601029, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 19398582, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16857306, handoff_in 16858610, handoff_dropped 0, unowned 0, rx_only_frames 9649415, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 19412577, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16873722, handoff_in 16873326, handoff_dropped 0, unowned 0, rx_only_frames 9643564, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 19406342, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16889389, handoff_in 16859737, handoff_dropped 0, unowned 2, rx_only_frames 9664031, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 140000 (steady), all lanes: handoff_out 134906884, handoff_in 134906884, handoff_dropped 0, unowned 4, rx_only_frames 77087170, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 140000 (steady) by lane: lane 0: tcp_frames 19398556, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16851055, handoff_in 16869354, handoff_dropped 0, unowned 0, rx_only_frames 9613569, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 19390312, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16886853, handoff_in 16861336, handoff_dropped 0, unowned 2, rx_only_frames 9652697, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 19394002, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16878320, handoff_in 16855131, handoff_dropped 0, unowned 0, rx_only_frames 9636614, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 19393004, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16872071, handoff_in 16876827, handoff_dropped 0, unowned 0, rx_only_frames 9635642, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 19401340, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16809924, handoff_in 16872276, handoff_dropped 0, unowned 0, rx_only_frames 9598562, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 19385705, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16853001, handoff_in 16851068, handoff_dropped 0, unowned 0, rx_only_frames 9647170, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 19393029, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16870619, handoff_in 16860041, handoff_dropped 0, unowned 0, rx_only_frames 9640558, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 19403973, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 16885041, handoff_in 16860851, handoff_dropped 0, unowned 2, rx_only_frames 9662358, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 140000 (steady), all lanes: handoff_out 663656058, handoff_in 663656058, handoff_dropped 0, unowned 4, rx_only_frames 379305849, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 140000 (steady) by lane: lane 0: tcp_frames 95454292, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 82868898, handoff_in 82991978, handoff_dropped 0, unowned 0, rx_only_frames 47304884, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 95429738, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 83074699, handoff_in 82980030, handoff_dropped 0, unowned 2, rx_only_frames 47501697, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 95484188, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 83024589, handoff_in 82970336, handoff_dropped 0, unowned 0, rx_only_frames 47424700, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 95427174, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 83021633, handoff_in 83035293, handoff_dropped 0, unowned 0, rx_only_frames 47419073, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 95385086, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 82706324, handoff_in 82945668, handoff_dropped 0, unowned 0, rx_only_frames 47246913, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 95412838, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 82873832, handoff_in 82933944, handoff_dropped 0, unowned 0, rx_only_frames 47440652, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 95409081, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 83011487, handoff_in 82940091, handoff_dropped 0, unowned 0, rx_only_frames 47440263, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 95360242, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 83074596, handoff_in 82858718, handoff_dropped 0, unowned 2, rx_only_frames 47527667, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 140000 (steady), all lanes: handoff_out 1985776679, handoff_in 1985776679, handoff_dropped 0, unowned 6, rx_only_frames 1134959926, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 140000 (steady) by lane: lane 0: tcp_frames 285567637, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 247972432, handoff_in 248304051, handoff_dropped 0, unowned 0, rx_only_frames 141555849, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 285476273, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 248578945, handoff_in 248248873, handoff_dropped 0, unowned 3, rx_only_frames 142135689, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 285618342, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 248437610, handoff_in 248210467, handoff_dropped 0, unowned 0, rx_only_frames 141906151, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 285553879, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 248404648, handoff_in 248490008, handoff_dropped 0, unowned 0, rx_only_frames 141874282, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 285493922, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 247458604, handoff_in 248283433, handoff_dropped 0, unowned 0, rx_only_frames 141375646, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 285471532, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 247968910, handoff_in 248142111, handoff_dropped 0, unowned 1, rx_only_frames 141948020, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 285418574, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 248386681, handoff_in 248138196, handoff_dropped 0, unowned 0, rx_only_frames 141948632, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 285352470, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 248568849, handoff_in 247959540, handoff_dropped 0, unowned 2, rx_only_frames 142215657, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0
- session_rate 140000 (overload), all lanes: handoff_out 94678367, handoff_in 94678367, handoff_dropped 0, unowned 4, rx_only_frames 54028849, dropped_owner_idle 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0, ring_high_water 4096, drop_owner_age_max_us 0
  - session_rate 140000 (overload) by lane: lane 0: tcp_frames 13927072, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 11783503, handoff_in 12132517, handoff_dropped 0, unowned 0, rx_only_frames 6735714, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 1: tcp_frames 13466479, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 11874161, handoff_in 11722609, handoff_dropped 0, unowned 2, rx_only_frames 6771101, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 2: tcp_frames 13540532, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 11853704, handoff_in 11783336, handoff_dropped 0, unowned 0, rx_only_frames 6754873, ring_high_water 1364, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 3: tcp_frames 13497594, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 11851830, handoff_in 11753805, handoff_dropped 0, unowned 0, rx_only_frames 6755875, ring_high_water 1565, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 4: tcp_frames 13686914, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 11792854, handoff_in 11916410, handoff_dropped 0, unowned 0, rx_only_frames 6729309, ring_high_water 1680, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 5: tcp_frames 13343435, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 11854682, handoff_in 11612215, handoff_dropped 0, unowned 0, rx_only_frames 6760116, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 6: tcp_frames 13648916, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 11822303, handoff_in 11886101, handoff_dropped 0, unowned 0, rx_only_frames 6750964, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0; lane 7: tcp_frames 13640536, udp_datagrams_sent 0, delivered 0, accepted 0, handoff_out 11845330, handoff_in 11871374, handoff_dropped 0, unowned 2, rx_only_frames 6770897, ring_high_water 4096, dropped_owner_idle 0, drop_owner_age_max_us 0, kernel_rx_dropped 0, kernel_rx_ring_full 0, kernel_rx_fill_empty 0

## Receive queues of each port while the agent runs

- af_xdp, port client0 on `eth1`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)
- af_xdp, port server0 on `eth2`: 16 receive queues (lane queues 0,1,2,3,4,5,6,7, receive only 8:copy,9:copy,10:copy,11:copy,12:copy,13:copy,14:copy,15:copy)

## Memory guard

- af_xdp session_rate 140000 steady: both: ceiling 719867 session sides of 18 KiB (budget 12653 MiB of 14754 MiB available); --memory-limit SIZE or off changes it | ceiling 719867 session sides of 18 KiB (budget 12653 MiB of 14754 MiB available), peak live 2321, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12200 probes, least available 14602 MiB, process grew 168 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 140000 steady: both: ceiling 719970 session sides of 18 KiB (budget 12655 MiB of 14756 MiB available); --memory-limit SIZE or off changes it | ceiling 719970 session sides of 18 KiB (budget 12655 MiB of 14756 MiB available), peak live 1744, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12204 probes, least available 14627 MiB, process grew 154 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 140000 steady: both: ceiling 720253 session sides of 18 KiB (budget 12660 MiB of 14761 MiB available); --memory-limit SIZE or off changes it | ceiling 720253 session sides of 18 KiB (budget 12660 MiB of 14761 MiB available), peak live 1636, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 12209 probes, least available 14617 MiB, process grew 152 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 140000 steady: both: ceiling 719748 session sides of 18 KiB (budget 12651 MiB of 14751 MiB available); --memory-limit SIZE or off changes it | ceiling 719748 session sides of 18 KiB (budget 12651 MiB of 14751 MiB available), peak live 2330, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 59032 probes, least available 14585 MiB, process grew 185 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 140000 steady: both: ceiling 719220 session sides of 18 KiB (budget 12642 MiB of 14741 MiB available); --memory-limit SIZE or off changes it | ceiling 719220 session sides of 18 KiB (budget 12642 MiB of 14741 MiB available), peak live 3016, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 176100 probes, least available 14564 MiB, process grew 185 MiB at most, refusals waiting 0 at most
- af_xdp session_rate 140000 overload: both: ceiling 714772 session sides of 18 KiB (budget 12564 MiB of 14651 MiB available); --memory-limit SIZE or off changes it | ceiling 714772 session sides of 18 KiB (budget 12564 MiB of 14651 MiB available), peak live 361135, refused 1349909 (ceiling 0, memory pressure 0, process memory 714821, of them accepts 328444, never started 0, held back by the open loop cap 635088), 9438 probes, least available 2070 MiB, process grew 12574 MiB at most, refusals waiting 256 at most | refused 1349909 session sides (714821 because the process grew by its budget of 12564 MiB, 635088 starts that the open loop cap held back), so the verdict is fail whatever the criteria say

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| af_xdp | session_rate 140000 steady | 2,321 | 14,754 | 14,602 | 67.1 | 0 | no |
| af_xdp | session_rate 140000 steady | 1,744 | 14,756 | 14,627 | 75.7 | 0 | no |
| af_xdp | session_rate 140000 steady | 1,636 | 14,761 | 14,617 | 90.1 | 0 | no |
| af_xdp | session_rate 140000 steady | 2,330 | 14,751 | 14,585 | 73.0 | 0 | no |
| af_xdp | session_rate 140000 steady | 3,016 | 14,741 | 14,564 | 60.1 | 0 | no |
| af_xdp | session_rate 140000 overload | 361,135 | 14,651 | 2,070 | 35.7 | 1,349,909 | memory bound |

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

- af_xdp session_rate 140000 steady: load 14.32, guest CPU busy 92.3%, steal 0.0%, passed True
- af_xdp session_rate 140000 steady: load 14.69, guest CPU busy 92.3%, steal 0.0%, passed True
- af_xdp session_rate 140000 steady: load 14.7, guest CPU busy 92.3%, steal 0.0%, passed True
- af_xdp session_rate 140000 steady: load 13.2, guest CPU busy 93.3%, steal 0.0%, passed True
- af_xdp session_rate 140000 steady: load 13.28, guest CPU busy 93.5%, steal 0.0%, passed True
- af_xdp session_rate 140000 overload: load 13.35, guest CPU busy 86.0%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
