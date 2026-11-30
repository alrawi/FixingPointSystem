# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-43-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | no level passed in every repeat | not run | n/a | 100,000 | 0.0% | n/a |

The compared level of a backend is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat. The range is the best of any one repeat. It is shown and never compared. A cell that is still the top of its ladder has no ratio and no verdict:

| Benchmark | Backend | Repeats | Range (best of one repeat) | Compared level | Lowest level above it that no repeat passed in full | Gap | Bracketed | Top of ladder |
|---|---|---|---|---|---|---|---|---|
| session_rate | kernel | 1 | 0 to 0 | none | none | n/a | NO | no |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | 76,388 | not run |

## Failed sessions

- kernel session_rate 121000: {'unexpected_reset': 188851}
- kernel session_rate 127000: {'unexpected_reset': 371080}
- kernel session_rate 133000: {'unexpected_reset': 408564}
- kernel session_rate 140000: {'unexpected_reset': 464380}

## Levels that may have failed for a reason of the setup

- None: every level ended with exit code 0 or 1 and no level refused a connect.

## Datapath lanes (AF_XDP)

- No lane line in the agent log.

## Receive queues of each port while the agent runs

- No port was bound by the agent (the kernel backend binds none).

## Memory guard

- kernel session_rate 121000: server: ceiling 283923 session sides of 20 KiB (budget 5545 MiB of 15129 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 283923 session sides of 20 KiB (budget 5545 MiB of 15129 MiB available), peak live 209151, refused 188851 (ceiling 0, memory pressure 0, process memory 188851, of them accepts 188851, never started 0, held back by the open loop cap 0), 5368 probes, least available 2474 MiB, process grew 5547 MiB at most, refusals waiting 0 at most | refused 188851 session sides (188851 because the process grew by its budget of 5545 MiB), so the verdict is fail whatever the criteria say; client: ceiling 283875 session sides of 20 KiB (budget 5544 MiB of 15126 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 283875 session sides of 20 KiB (budget 5544 MiB of 15126 MiB available), peak live 209157, refused 188565 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 188565), 1514 probes, least available 2475 MiB, process grew 5067 MiB at most, refusals waiting 0 at most | refused 188565 session sides (188565 starts that the open loop cap held back), so the verdict is fail whatever the criteria say
- kernel session_rate 127000: server: ceiling 284087 session sides of 20 KiB (budget 5548 MiB of 15137 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284087 session sides of 20 KiB (budget 5548 MiB of 15137 MiB available), peak live 211828, refused 371080 (ceiling 0, memory pressure 0, process memory 371080, of them accepts 371080, never started 0, held back by the open loop cap 0), 5369 probes, least available 2435 MiB, process grew 5551 MiB at most, refusals waiting 0 at most | refused 371080 session sides (371080 because the process grew by its budget of 5548 MiB), so the verdict is fail whatever the criteria say; client: ceiling 284078 session sides of 20 KiB (budget 5548 MiB of 15137 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284078 session sides of 20 KiB (budget 5548 MiB of 15137 MiB available), peak live 212260, refused 266221 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 266221), 1460 probes, least available 2435 MiB, process grew 5206 MiB at most, refusals waiting 0 at most | refused 266221 session sides (266221 starts that the open loop cap held back), so the verdict is fail whatever the criteria say
- kernel session_rate 133000: server: ceiling 284080 session sides of 20 KiB (budget 5548 MiB of 15137 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284080 session sides of 20 KiB (budget 5548 MiB of 15137 MiB available), peak live 210754, refused 408564 (ceiling 0, memory pressure 0, process memory 408564, of them accepts 408564, never started 0, held back by the open loop cap 0), 5371 probes, least available 2404 MiB, process grew 5552 MiB at most, refusals waiting 0 at most | refused 408564 session sides (408564 because the process grew by its budget of 5548 MiB), so the verdict is fail whatever the criteria say; client: ceiling 284042 session sides of 20 KiB (budget 5547 MiB of 15135 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284042 session sides of 20 KiB (budget 5547 MiB of 15135 MiB available), peak live 211456, refused 298586 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 298586), 1459 probes, least available 2404 MiB, process grew 5214 MiB at most, refusals waiting 0 at most | refused 298586 session sides (298586 starts that the open loop cap held back), so the verdict is fail whatever the criteria say
- kernel session_rate 140000: server: ceiling 284322 session sides of 20 KiB (budget 5553 MiB of 15149 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284322 session sides of 20 KiB (budget 5553 MiB of 15149 MiB available), peak live 215712, refused 464380 (ceiling 0, memory pressure 0, process memory 464380, of them accepts 464380, never started 0, held back by the open loop cap 0), 5370 probes, least available 2378 MiB, process grew 5561 MiB at most, refusals waiting 0 at most | refused 464380 session sides (464380 because the process grew by its budget of 5553 MiB), so the verdict is fail whatever the criteria say; client: ceiling 284270 session sides of 20 KiB (budget 5552 MiB of 15147 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 284270 session sides of 20 KiB (budget 5552 MiB of 15147 MiB available), peak live 215981, refused 334113 (ceiling 0, memory pressure 0, process memory 0, of them accepts 0, never started 0, held back by the open loop cap 334113), 1460 probes, least available 2379 MiB, process grew 5287 MiB at most, refusals waiting 0 at most | refused 334113 session sides (334113 starts that the open loop cap held back), so the verdict is fail whatever the criteria say

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| kernel | session_rate 121000 | 418,308 | 15,129 | 2,474 | 31.0 | 377,416 | memory bound |
| kernel | session_rate 127000 | 424,088 | 15,137 | 2,435 | 30.7 | 637,301 | memory bound |
| kernel | session_rate 133000 | 422,210 | 15,137 | 2,404 | 30.9 | 707,150 | memory bound |
| kernel | session_rate 140000 | 431,693 | 15,149 | 2,378 | 30.3 | 798,493 | memory bound |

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

## Ports and bound XDP mode

- kernel, client port `eth1`: driver virtio_net, MTU 1500, channels combined 8 of 16
- kernel, server port `eth2`: driver virtio_net, MTU 1500, channels combined 8 of 16
  - neighbor limits of the initial namespace during the run: gc_thresh1 128 to 8192, gc_thresh2 512 to 32768, gc_thresh3 1024 to 65536

## Load of the host during the runs

- kernel session_rate 121000: load 1.66, guest CPU busy 25.3%, steal 0.0%, passed False
- kernel session_rate 127000: load 1.95, guest CPU busy 24.2%, steal 0.0%, passed False
- kernel session_rate 133000: load 2.08, guest CPU busy 24.3%, steal 0.0%, passed False
- kernel session_rate 140000: load 2.12, guest CPU busy 24.9%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
