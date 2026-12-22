# QA-14: the guest session of 2026-12-22 (concurrency levels open at 100,000 sessions a second)

The one guest session of QA-14 (bug #850), under the rule written before it in the QA-14 entry of `plan/work-packages.yaml`. The change is in the benchmark and not in the engine. The runs are readings of this package and no cell of QA-06.

- **When and where.** 09:39 to 09:56 UTC, fps-qa06, 16 vCPU, kernel 7.0.0-48-generic, the two E810 ports (`ice`, 16 combined queues), 16 workers, the memory guard at its default, no agent flag, `--max-extensions 0`, `steal.sh` running. The script is `raw/qa14/qa14.sh`.
- **Agent.** main at `cf536857`, sha256 `5991cc6452d1318f252b634585586930aaf7ee3a530e62dc38caf8146f19c902`. `bench/qa06` at `40272ee3` (the head of the package).
- **Order.** The discarded run (AF_XDP, 484,000), three AF_XDP rounds (484,000, 1,000,000, 2,000,000), the AF_XDP readings, three kernel rounds (1,000,000, 2,000,000), the kernel readings.
- **Run names.** `x-r<round>-<level>-X` AF_XDP, `k-r<round>-<level>-K` kernel, `xr-` and `kr-fixed-2000000` the fixed ramp of before (`--concurrency-open-rate 0`, diagnostic), `xr-` and `kr-2200000` the readings at 2,200,000 under the profile.

## The bars of the rule and the reading of bug #850

| Clause | What the rule asks | What the files show |
|---|---|---|
| (1) | AF_XDP passes 484,000 and 1,000,000 three of three, `hub_reset_queue_full` 0 | **Holds.** 6 of 6 pass, `held_low` equal to the level in each, 0 failed sessions, `hub_reset_queue_full` 0 in each. |
| (2) | The kernel backend passes 1,000,000 and 2,000,000 three of three | **Holds.** 6 of 6 pass, `held_low` equal to the level in each, 0 failed sessions. |
| (4), the reading | AF_XDP passes 2,000,000 three of three, `held_low` at least 1,998,000, `hub_reset_queue_full` 0 | **Met.** 3 of 3 pass, `held_low` 2,000,000 in each, 0 failed sessions, `hub_reset_queue_full` 0 in each. |

Clause (3), the tests, lint and the paths of the diff, is a check of the branch and not of this session. Whether bug #850 closes and whether the package merges is the vetting agent's decision; this file does not decide it.

## Readings (no bar)

- **AF_XDP, fixed ramp, 2,000,000** (`xr-fixed-2000000-X`): fails. 5.7086% of the sessions failed (client: `connect_timeout` 120,898 and `internal` 10; server: `peer_closed` 8), the server side never held the level (`held_low` 743,017), the client had started 20.2% at its first steady line, 2,427,944 SYNs were dropped at a full backlog, and 668,666 frames were dropped between lanes after the hold.
- **Kernel, fixed ramp, 2,000,000** (`kr-fixed-2000000-K`): fails the held reading (`held_low` 849,983, 24.6% started, held after 13.8 s). The agent's own verdict is pass, with 4 `connect_timeout` (0.0002%): the reading of before QA-14 would have passed this level.
- **2,200,000 under the profile** passes on both backends, `held_low` 2,200,000, no failed session.
- **SYNs dropped at a full backlog** are 0 in every AF_XDP run under the profile.

## What a reader should know

- **How the lines are read.** The first lines of the steady phase are not read, because a line can be one snapshot old: the window of `held_low` starts 1.5 s after the first steady line of the client. "Held after" (seconds to held) is the time of the first line that shows the level, so it is an upper bound to the nearest snapshot.
- **Older counts, not missing sessions.** The kernel server side shows 96.2 to 98.6% of the level at the last server line before the client's first steady line (AF_XDP under the profile: 99.5 to 99.9%), and the kernel client shows 98.75% started at 1,000,000. These are counts that can be one snapshot old.
- **The kernel arm prints no `stack second` line**, so it has no figure for SYN drops, offers at a full queue, hub resets, lane CPU or run queue waits. Those cells read n/a.
- **`handoff_dropped`** is the total of the `stack second` line at ramp + 10 s (opening and hold: no held session ends before then) and what was added after it (close). Under the profile both are 0.
- **Peak closes a second** is the largest gain of `sessions.succeeded` between two snapshot lines at least 0.5 s apart, divided by their distance.
- **Not in the files**, and so not checked here: that the agent was built before the session with no build during it, that no other session was on the guest, which vCPUs sit on which cores, and the switch between the ports.

## Raw files

The archive of the whole set of the session is 2 MB, so **every raw file is committed**, under `raw/qa14/` (3.0 MB), the agent logs gzipped.

- `raw/SHA256SUMS`: the SHA-256 of each of the 263 raw files as the runs wrote them. The SHA-256 of that list is `36e0af9563e7b01d7a54d31b77ebee70e22f8a6fb1a61c4d7814f6869a0cc392`.
- `raw/SHA256SUMS.published`: the same files as they are here (jsonl and agent logs gzipped, MAC addresses replaced by `<removed>`). Check with `cd raw/qa14 && sha256sum -c ../SHA256SUMS.published`. Against `SHA256SUMS`, with the gzipped files compared after decompression, 223 files match and 40 differ: the 20 plans and the 20 result documents, where MAC addresses were replaced.
- `raw/ARCHIVES.sha256`: the archive of all raw files, `qa14.tgz`, 2,133,767 bytes, sha256 `35ecb9cfa7715e734ef363f22955e56757cba85002dce3f060577bf90211ff66`. The archive is not committed; identical copies are on the guest and on the owner's laptop.
- `lines.txt.gz` (for every run the settings, the `stack second` and `stack lock lane` lines at the two ends of the hold and the last of each, the lane lines, the guard lines and the final totals) and `seconds.tsv.gz` (every snapshot line of each side) are written by `python3 -I extract.py files .`.
- Every table below is the output of `python3 -I extract.py report .`, which reads only committed files and stops if the held reading of a record differs from what `qa06_parse.held_reading` gives for its lines.

## Tables

### Run checks

- 20 runs in `exits.txt`, in this order: discard-484000-X, x-r1-484000-X, x-r1-1000000-X, x-r1-2000000-X, x-r2-484000-X, x-r2-1000000-X, x-r2-2000000-X, x-r3-484000-X, x-r3-1000000-X, x-r3-2000000-X, xr-fixed-2000000-X, xr-2200000-X, k-r1-1000000-K, k-r1-2000000-K, k-r2-1000000-K, k-r2-2000000-K, k-r3-1000000-K, k-r3-2000000-K, kr-fixed-2000000-K, kr-2200000-K.
- First to last snapshot: 09:39:50 to 09:55:41 UTC.
- Steal over `steal.tsv`: 634 ticks of 1522152 (0.042%), 966 samples.
- AF_XDP settings line: `lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0`.
- Lanes of the AF_XDP runs: [16]. Workers of every run: [16].

### Verdicts and the held reading

| Run | Passed | Agent verdict, exit | Ramp s | Failed, client | Failed, server | Failed ratio | held_low | Held after s | Started at end of ramp |
|---|---|---|---|---|---|---|---|---|---|
| discard-484000-X | yes | pass, 0 | 5 | none | none | 0.0000% | 484,000 | 6 | 99.99% |
| x-r1-484000-X | yes | pass, 0 | 5 | none | none | 0.0000% | 484,000 | 6 | 99.99% |
| x-r1-1000000-X | yes | pass, 0 | 10 | none | none | 0.0000% | 1,000,000 | 11 | 100.00% |
| x-r1-2000000-X | yes | pass, 0 | 20 | none | none | 0.0000% | 2,000,000 | 20 | 100.00% |
| x-r2-484000-X | yes | pass, 0 | 5 | none | none | 0.0000% | 484,000 | 6 | 99.99% |
| x-r2-1000000-X | yes | pass, 0 | 10 | none | none | 0.0000% | 1,000,000 | 11 | 99.99% |
| x-r2-2000000-X | yes | pass, 0 | 20 | none | none | 0.0000% | 2,000,000 | 20 | 100.00% |
| x-r3-484000-X | yes | pass, 0 | 5 | none | none | 0.0000% | 484,000 | 6 | 99.99% |
| x-r3-1000000-X | yes | pass, 0 | 10 | none | none | 0.0000% | 1,000,000 | 11 | 100.00% |
| x-r3-2000000-X | yes | pass, 0 | 20 | none | none | 0.0000% | 2,000,000 | 20 | 100.00% |
| xr-fixed-2000000-X | NO | fail, 1, diagnostic | 3 | connect_timeout 120,898, internal 10 | peer_closed 8 | 5.7086% | 743,017 | never | 20.20% (offer bound) |
| xr-2200000-X | yes | pass, 0 | 22 | none | none | 0.0000% | 2,200,000 | 22 | 100.00% |
| k-r1-1000000-K | yes | pass, 0 | 10 | none | none | 0.0000% | 1,000,000 | 11.7 | 98.75% |
| k-r1-2000000-K | yes | pass, 0 | 20 | none | none | 0.0000% | 2,000,000 | 20.7 | 99.37% |
| k-r2-1000000-K | yes | pass, 0 | 10 | none | none | 0.0000% | 1,000,000 | 11.7 | 98.75% |
| k-r2-2000000-K | yes | pass, 0 | 20 | none | none | 0.0000% | 2,000,000 | 20.7 | 99.37% |
| k-r3-1000000-K | yes | pass, 0 | 10 | none | none | 0.0000% | 1,000,000 | 11.7 | 98.75% |
| k-r3-2000000-K | yes | pass, 0 | 20 | none | none | 0.0000% | 2,000,000 | 20.7 | 99.37% |
| kr-fixed-2000000-K | NO | pass, 1, diagnostic | 3 | connect_timeout 4 | none | 0.0002% | 849,983 | 13.8 | 24.63% (offer bound) |
| kr-2200000-K | yes | pass, 0 | 22 | none | none | 0.0000% | 2,200,000 | 23.8 | 99.71% |

### Drops, resets and closes

| Run | syn_dropped_backlog | accept_full | hub_reset_queue_full | handoff_dropped, opening and hold | handoff_dropped, close | Most in SYN-SENT | Peak closes/s, client | Peak closes/s, server |
|---|---|---|---|---|---|---|---|---|
| discard-484000-X | 0 | 0 | 0 | 0 | 0 | 35 | 97,357 | 97,124 |
| x-r1-484000-X | 0 | 0 | 0 | 0 | 0 | 49 | 97,064 | 97,026 |
| x-r1-1000000-X | 0 | 0 | 0 | 0 | 0 | 57 | 100,779 | 100,797 |
| x-r1-2000000-X | 0 | 0 | 0 | 0 | 0 | 86 | 102,384 | 102,124 |
| x-r2-484000-X | 0 | 0 | 0 | 0 | 0 | 47 | 97,216 | 96,942 |
| x-r2-1000000-X | 0 | 0 | 0 | 0 | 0 | 48 | 101,292 | 100,994 |
| x-r2-2000000-X | 0 | 0 | 0 | 0 | 0 | 91 | 101,055 | 101,068 |
| x-r3-484000-X | 0 | 0 | 0 | 0 | 0 | 55 | 97,189 | 97,004 |
| x-r3-1000000-X | 0 | 0 | 0 | 0 | 0 | 75 | 100,802 | 100,826 |
| x-r3-2000000-X | 0 | 0 | 0 | 0 | 0 | 70 | 102,220 | 101,941 |
| xr-fixed-2000000-X | 2,427,944 | 1,492,080 | 0 | 10,462 | 668,666 | 354,233 | 594,299 | 724,465 |
| xr-2200000-X | 0 | 0 | 0 | 0 | 0 | 73 | 101,499 | 101,451 |
| k-r1-1000000-K | n/a | n/a | n/a | n/a | n/a | n/a | 100,027 | 100,039 |
| k-r1-2000000-K | n/a | n/a | n/a | n/a | n/a | n/a | 112,296 | 100,048 |
| k-r2-1000000-K | n/a | n/a | n/a | n/a | n/a | n/a | 106,392 | 106,260 |
| k-r2-2000000-K | n/a | n/a | n/a | n/a | n/a | n/a | 112,329 | 100,032 |
| k-r3-1000000-K | n/a | n/a | n/a | n/a | n/a | n/a | 112,545 | 106,254 |
| k-r3-2000000-K | n/a | n/a | n/a | n/a | n/a | n/a | 112,409 | 100,043 |
| kr-fixed-2000000-K | n/a | n/a | n/a | n/a | n/a | n/a | 354,794 | 279,837 |
| kr-2200000-K | n/a | n/a | n/a | n/a | n/a | n/a | 112,484 | 106,267 |

### Memory, CPU and steal

| Run | KiB per side | Peak live sides | Refused | Least available MiB | Guest CPU busy % | Steal % |
|---|---|---|---|---|---|---|
| discard-484000-X | 15.0 | 968,000 | 0 | 111,823 | 31.6 | 0 |
| x-r1-484000-X | 14.6 | 968,000 | 0 | 111,853 | 31.9 | 0 |
| x-r1-1000000-X | 15.0 | 2,000,000 | 0 | 96,357 | 43.7 | 0 |
| x-r1-2000000-X | 15.3 | 4,000,000 | 0 | 66,400 | 52.7 | 0 |
| x-r2-484000-X | 15.4 | 968,000 | 0 | 111,876 | 32.1 | 0 |
| x-r2-1000000-X | 14.9 | 2,000,000 | 0 | 96,360 | 43.3 | 0 |
| x-r2-2000000-X | 15.3 | 4,000,000 | 0 | 66,448 | 52.5 | 0 |
| x-r3-484000-X | 15.3 | 968,000 | 0 | 111,895 | 32 | 0 |
| x-r3-1000000-X | 15.0 | 2,000,000 | 0 | 96,428 | 42.8 | 0 |
| x-r3-2000000-X | 15.3 | 4,000,000 | 0 | 66,419 | 53 | 0 |
| xr-fixed-2000000-X | 15.9 | 3,996,853 | 0 | 64,482 | 51.6 | 0 |
| xr-2200000-X | 15.2 | 4,400,000 | 0 | 60,448 | 53 | 0 |
| k-r1-1000000-K | 18.4 | 2,000,000 | 0 | 90,822 | 10.7 | 0.1 |
| k-r1-2000000-K | 18.4 | 4,000,000 | 0 | 54,851 | 18.5 | 0.1 |
| k-r2-1000000-K | 18.4 | 2,000,000 | 0 | 90,846 | 10.4 | 0.1 |
| k-r2-2000000-K | 18.4 | 4,000,000 | 0 | 54,851 | 18 | 0.1 |
| k-r3-1000000-K | 18.4 | 2,000,000 | 0 | 90,848 | 10.9 | 0.1 |
| k-r3-2000000-K | 18.4 | 4,000,000 | 0 | 54,856 | 18.6 | 0.1 |
| kr-fixed-2000000-K | 19.2 | 3,999,648 | 0 | 51,934 | 34.7 | 0 |
| kr-2200000-K | 18.4 | 4,400,000 | 0 | 47,616 | 20.2 | 0.1 |

### Lane CPU and run queue waits (AF_XDP)

Ramp: from the start to the last `stack second` line of the ramp. Hold: from 2 s after the ramp to 10 s after it.

| Run | Lane CPU, vCPU (ramp / hold) | Lane rq wait, s/s | Server worker rq wait, s/s | Client worker rq wait, s/s |
|---|---|---|---|---|
| discard-484000-X | 8.64 / 0.54 | 2.90 / 0.00 | 2.11 / 0.00 | 3.07 / 0.00 |
| x-r1-484000-X | 8.65 / 0.56 | 2.96 / 0.01 | 2.18 / 0.00 | 3.13 / 0.00 |
| x-r1-1000000-X | 8.68 / 0.55 | 3.30 / 0.00 | 2.38 / 0.01 | 3.29 / 0.01 |
| x-r1-2000000-X | 8.71 / 0.56 | 3.36 / 0.00 | 2.40 / 0.01 | 3.31 / 0.01 |
| x-r2-484000-X | 8.65 / 0.55 | 2.98 / 0.00 | 2.18 / 0.00 | 3.12 / 0.00 |
| x-r2-1000000-X | 8.63 / 0.56 | 3.34 / 0.00 | 2.36 / 0.00 | 3.28 / 0.00 |
| x-r2-2000000-X | 8.71 / 0.57 | 3.30 / 0.00 | 2.36 / 0.01 | 3.29 / 0.01 |
| x-r3-484000-X | 8.67 / 0.56 | 2.92 / 0.00 | 2.12 / 0.00 | 3.09 / 0.00 |
| x-r3-1000000-X | 8.70 / 0.57 | 3.18 / 0.00 | 2.30 / 0.01 | 3.22 / 0.01 |
| x-r3-2000000-X | 8.72 / 0.57 | 3.41 / 0.00 | 2.43 / 0.01 | 3.34 / 0.01 |
| xr-fixed-2000000-X | 3.05 / 4.26 | 7.73 / 7.89 | 4.65 / 6.25 | 6.96 / 6.93 |
| xr-2200000-X | 8.66 / 0.57 | 3.35 / 0.00 | 2.39 / 0.01 | 3.31 / 0.01 |

### Memory guard lines

- discard-484000-X both: `ceiling 6256574 session sides of 18 KiB (budget 109978 MiB of 125982 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2008 probes, least available 111823 MiB, process grew 14499 MiB at most, refusals waiting 0 at most`
- x-r1-484000-X both: `ceiling 6241869 session sides of 18 KiB (budget 109720 MiB of 125687 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2006 probes, least available 111853 MiB, process grew 14499 MiB at most, refusals waiting 0 at most`
- x-r1-1000000-X both: `ceiling 6236964 session sides of 18 KiB (budget 109634 MiB of 125588 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 3028 probes, least available 96357 MiB, process grew 29899 MiB at most, refusals waiting 0 at most`
- x-r1-2000000-X both: `ceiling 6256418 session sides of 18 KiB (budget 109976 MiB of 125979 MiB available), peak live 4000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 5026 probes, least available 66400 MiB, process grew 59747 MiB at most, refusals waiting 0 at most`
- x-r2-484000-X both: `ceiling 6278459 session sides of 18 KiB (budget 110363 MiB of 126422 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2010 probes, least available 111876 MiB, process grew 14499 MiB at most, refusals waiting 0 at most`
- x-r2-1000000-X both: `ceiling 6234251 session sides of 18 KiB (budget 109586 MiB of 125534 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 3016 probes, least available 96360 MiB, process grew 29898 MiB at most, refusals waiting 0 at most`
- x-r2-2000000-X both: `ceiling 6258757 session sides of 18 KiB (budget 110017 MiB of 126026 MiB available), peak live 4000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 5037 probes, least available 66448 MiB, process grew 59744 MiB at most, refusals waiting 0 at most`
- x-r3-484000-X both: `ceiling 6275399 session sides of 18 KiB (budget 110309 MiB of 126360 MiB available), peak live 968000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2002 probes, least available 111895 MiB, process grew 14500 MiB at most, refusals waiting 0 at most`
- x-r3-1000000-X both: `ceiling 6243560 session sides of 18 KiB (budget 109750 MiB of 125721 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 3017 probes, least available 96428 MiB, process grew 29899 MiB at most, refusals waiting 0 at most`
- x-r3-2000000-X both: `ceiling 6258614 session sides of 18 KiB (budget 110014 MiB of 126023 MiB available), peak live 4000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 5023 probes, least available 66419 MiB, process grew 59748 MiB at most, refusals waiting 0 at most`
- xr-fixed-2000000-X both: `ceiling 6276116 session sides of 18 KiB (budget 110322 MiB of 126375 MiB available), peak live 3996853, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 3292 probes, least available 64482 MiB, process grew 61647 MiB at most, refusals waiting 0 at most`
- xr-2200000-X both: `ceiling 6252291 session sides of 18 KiB (budget 109903 MiB of 125896 MiB available), peak live 4400000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 5417 probes, least available 60448 MiB, process grew 65684 MiB at most, refusals waiting 0 at most`
- k-r1-1000000-K server: `ceiling 2427871 session sides of 20 KiB (budget 47419 MiB of 126792 MiB available), peak live 1000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6094 probes, least available 90822 MiB, process grew 14929 MiB at most, refusals waiting 0 at most`
- k-r1-1000000-K client: `ceiling 2427829 session sides of 20 KiB (budget 47418 MiB of 126790 MiB available), peak live 1000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2972 probes, least available 90822 MiB, process grew 14791 MiB at most, refusals waiting 0 at most`
- k-r1-2000000-K server: `ceiling 2428764 session sides of 20 KiB (budget 47436 MiB of 126839 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 7192 probes, least available 54851 MiB, process grew 29833 MiB at most, refusals waiting 0 at most`
- k-r1-2000000-K client: `ceiling 2428678 session sides of 20 KiB (budget 47435 MiB of 126834 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 4969 probes, least available 54851 MiB, process grew 29557 MiB at most, refusals waiting 0 at most`
- k-r2-1000000-K server: `ceiling 2429477 session sides of 20 KiB (budget 47450 MiB of 126876 MiB available), peak live 1000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6119 probes, least available 90846 MiB, process grew 14930 MiB at most, refusals waiting 0 at most`
- k-r2-1000000-K client: `ceiling 2429356 session sides of 20 KiB (budget 47448 MiB of 126870 MiB available), peak live 1000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2968 probes, least available 90846 MiB, process grew 14790 MiB at most, refusals waiting 0 at most`
- k-r2-2000000-K server: `ceiling 2429222 session sides of 20 KiB (budget 47445 MiB of 126863 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 7173 probes, least available 54851 MiB, process grew 29832 MiB at most, refusals waiting 0 at most`
- k-r2-2000000-K client: `ceiling 2429060 session sides of 20 KiB (budget 47442 MiB of 126854 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 4971 probes, least available 54851 MiB, process grew 29556 MiB at most, refusals waiting 0 at most`
- k-r3-1000000-K server: `ceiling 2428995 session sides of 20 KiB (budget 47441 MiB of 126851 MiB available), peak live 1000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6137 probes, least available 90849 MiB, process grew 14927 MiB at most, refusals waiting 0 at most`
- k-r3-1000000-K client: `ceiling 2428853 session sides of 20 KiB (budget 47438 MiB of 126844 MiB available), peak live 1000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2979 probes, least available 90848 MiB, process grew 14791 MiB at most, refusals waiting 0 at most`
- k-r3-2000000-K server: `ceiling 2429204 session sides of 20 KiB (budget 47445 MiB of 126862 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 7154 probes, least available 54856 MiB, process grew 29835 MiB at most, refusals waiting 0 at most`
- k-r3-2000000-K client: `ceiling 2429057 session sides of 20 KiB (budget 47442 MiB of 126854 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 4967 probes, least available 54856 MiB, process grew 29557 MiB at most, refusals waiting 0 at most`
- kr-fixed-2000000-K server: `ceiling 2428615 session sides of 20 KiB (budget 47433 MiB of 126831 MiB available), peak live 1999648, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 5406 probes, least available 51934 MiB, process grew 29820 MiB at most, refusals waiting 0 at most`
- kr-fixed-2000000-K client: `ceiling 2428500 session sides of 20 KiB (budget 47431 MiB of 126825 MiB available), peak live 2000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 3202 probes, least available 51934 MiB, process grew 30324 MiB at most, refusals waiting 0 at most`
- kr-2200000-K server: `ceiling 2427914 session sides of 20 KiB (budget 47420 MiB of 126795 MiB available), peak live 2200000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 7376 probes, least available 47616 MiB, process grew 32813 MiB at most, refusals waiting 0 at most`
- kr-2200000-K client: `ceiling 2427841 session sides of 20 KiB (budget 47418 MiB of 126791 MiB available), peak live 2200000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 5376 probes, least available 47617 MiB, process grew 32511 MiB at most, refusals waiting 0 at most`
