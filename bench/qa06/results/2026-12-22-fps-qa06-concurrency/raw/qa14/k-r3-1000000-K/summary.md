# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 16 vCPU, 125.8 GiB, kernel 7.0.0-48-generic (fps-qa06).

**Measured on 16 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures; concurrency: it must also be held, see below). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| concurrency | sessions | 1,000,000 (top of ladder) | not run | n/a | 2,000,000 | 50.0% | n/a |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| concurrency | kernel | 1 | 1,000,000 to 1,000,000 | 1,000,000 | none | n/a | NO | YES |

## Concurrency: opening and holding

A concurrency level opens at 100,000 sessions a second, the T1 figure for new sessions: its ramp is the larger of --ramp and the level over that rate, rounded up to a whole second (--concurrency-open-rate sets the rate, 0 keeps --ramp; another rate is diagnostic). A level counts as held when the server side holds at least 99.9% of it in every snapshot of the steady phase after its first 2 s, and the client had started at least 97% of it at its first snapshot of the steady phase; a level below that share is marked offer bound.

| Backend | Level | Ramp (s) | Open rate | Lowest held on the server side | Seconds to held | Started at the end of the ramp | Passed |
|---|---|---|---|---|---|---|---|
| kernel | concurrency 1e+06 | 10 | 100,000 | 1,000,000 | 11.7 | 98.7% | yes |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| concurrency | 1,000,000 | not run |

## Failed sessions

- No level failed a session.

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- No lane line in the agent log.

## Receive queues of each port while the agent runs

- No port was bound by the agent (the kernel backend binds none).

## Memory guard

- kernel concurrency 1e+06: server: ceiling 2428995 session sides of 20 KiB (budget 47441 MiB of 126851 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 2428995 session sides of 20 KiB (budget 47441 MiB of 126851 MiB available), peak live 1000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 6137 probes, least available 90849 MiB, process grew 14927 MiB at most, refusals waiting 0 at most; client: ceiling 2428853 session sides of 20 KiB (budget 47438 MiB of 126844 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 2428853 session sides of 20 KiB (budget 47438 MiB of 126844 MiB available), peak live 1000000, refused 0 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 0), 2979 probes, least available 90848 MiB, process grew 14791 MiB at most, refusals waiting 0 at most

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| kernel | concurrency 1e+06 | 2,000,000 | 126,851 | 90,848 | 18.4 | 0 | no |

## Memory for tier T1 (2,000,000 held sessions)

- kernel: 2,000,000 held sessions are 4,000,000 session sides. At the measured 18.4 KiB per side (concurrency 1e+06, 2,000,000 live sides) they hold 70 GiB, and the guard at its default needs about 81 GiB available to admit them (budget 7/8 of available less 256 MiB).

## Sysctls of the client and the server namespace

- kernel fs.file-max: client 9223372036854775807 (same)
- kernel fs.nr_open: client 2147483584 (same)
- kernel net.core.rmem_max: client 4194304 (same)
- kernel net.core.somaxconn: client 4096 (same)
- kernel net.core.wmem_max: client 4194304 (same)
- kernel net.ipv4.ip_local_port_range: client 32768 60999 (same)
- kernel net.ipv4.tcp_congestion_control: client cubic (same)
- kernel net.ipv4.tcp_max_syn_backlog: client 4096 (same)
- kernel net.ipv4.tcp_max_tw_buckets: client 262144 (same)
- kernel net.ipv4.tcp_syncookies: client 1 (same)
- kernel net.ipv4.tcp_tw_reuse: client 2 (same)

## Ports and bound XDP mode

- kernel, client port `enp8s0np0`: driver ice, MTU 1500, channels combined 16 of 16
- kernel, server port `enp9s0np1`: driver ice, MTU 1500, channels combined 16 of 16
  - neighbor limits of the initial namespace during the run: gc_thresh1 128 to 8192, gc_thresh2 512 to 32768, gc_thresh3 1024 to 65536

## Load of the host during the runs

- kernel concurrency 1e+06: load 2.34, guest CPU busy 10.9%, steal 0.1%, passed True

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
