# QA-06 benchmark summary

Host: Intel(R) Core(TM) Ultra 9 285HX, 8 vCPU, 15.6 GiB, kernel 7.0.0-43-generic (fps-qa06).

**Measured on 8 vCPU. Tier T1 is defined for 16 vCPU**, so the targets below are the 16 vCPU figures of the documents, not scaled. Read the percentage as the share of the 16 vCPU target that this guest reached.

A level counts as sustained when no more than 0.1% of its sessions failed and it reached 90% of its offered load (throughput: no failures). The table shows the best sustained level of each backend.

| Benchmark | Unit | Kernel | AF_XDP | AF_XDP / kernel | T1 target (16 vCPU) | Kernel % of T1 | AF_XDP % of T1 |
|---|---|---|---|---|---|---|---|
| session_rate | sessions/s | 121,401 (memory bound) | not run | n/a | 100,000 | 121.4% | n/a |

Range over the repeats of the ladder (best sustained level of each repeat) and the level that bounds it:

| Benchmark | Backend | Repeats | Range | Sustained level | Lowest failed level above it | Gap | Bracketed |
|---|---|---|---|---|---|---|---|
| session_rate | kernel | 3 | 113,351 to 121,401 | 121,000 | 127,000 | 5.0% | yes |

Targets quoted from:

- docs/spec/specification.md, Non-Functional Requirements, row T1 (AF_XDP, KVM or cloud VM, 16 vCPU), and decision 0014 Context

The TLS target is a proposal of Spike S2 (both sides emulated, full TLS 1.3, ECDSA P-256), not a row of the specification table. Concurrency levels stop below the 2,000,000 target, so that row shows how far the highest tested level went.

## Peak, regardless of failures

| Benchmark | Kernel peak | AF_XDP peak |
|---|---|---|
| session_rate | 121,401 | not run |

## Failed sessions

- kernel session_rate 121000: {'connect_refused': 235365, 'internal': 141377, 'unexpected_reset': 78399}
- kernel session_rate 127000: {'internal': 195904, 'unexpected_reset': 386}
- kernel session_rate 115000 repeat 2: {'internal': 182152, 'unexpected_reset': 27}
- kernel session_rate 133000 repeat 2: {'connect_refused': 271569, 'internal': 414605, 'peer_closed': 7753, 'unexpected_reset': 118072}
- kernel session_rate 140000 repeat 2: {'connect_refused': 471904, 'internal': 401767, 'peer_closed': 2516, 'unexpected_reset': 127429}
- kernel session_rate 115000 repeat 3: {'internal': 293015}
- kernel session_rate 140000 repeat 3: {'connect_refused': 492051, 'internal': 394203, 'peer_closed': 1994, 'unexpected_reset': 128719}

## Levels that may have failed for a reason of the setup

- kernel session_rate 121000 (vcpu, repeat 1): exit codes {'client': 1, 'server': -9}, NOT 0 or 1: {'server': -9}, failed {'connect_refused': 235365, 'internal': 141377, 'unexpected_reset': 78399}, server ListenOverflows 321511 ListenDrops 321511, runner error: the server ended before the client did, so late connects had no listener; the server process died from signal 9, logs {'server': ['session_rate-121000.server.jsonl', 'session_rate-121000.server.log'], 'client': ['session_rate-121000.client.jsonl', 'session_rate-121000.client.log']}
- kernel session_rate 127000 (vcpu, repeat 1): exit codes {'client': -9, 'server': 1}, NOT 0 or 1: {'client': -9}, failed {'internal': 195904, 'unexpected_reset': 386}, server ListenOverflows 0 ListenDrops 0, runner error: the client process died from signal 9, logs {'server': ['session_rate-127000.server.jsonl', 'session_rate-127000.server.log'], 'client': ['session_rate-127000.client.jsonl', 'session_rate-127000.client.log']}
- kernel session_rate 133000 (vcpu, repeat 1): exit codes {'client': -9, 'server': 1}, NOT 0 or 1: {'client': -9}, failed {}, server ListenOverflows 0 ListenDrops 0, runner error: the client process died from signal 9, logs {'server': ['session_rate-133000.server.jsonl', 'session_rate-133000.server.log'], 'client': ['session_rate-133000.client.jsonl', 'session_rate-133000.client.log']}
- kernel session_rate 140000 (vcpu, repeat 1): exit codes {'client': -9, 'server': 1}, NOT 0 or 1: {'client': -9}, failed {}, server ListenOverflows 0 ListenDrops 0, runner error: the client process died from signal 9, logs {'server': ['session_rate-140000.server.jsonl', 'session_rate-140000.server.log'], 'client': ['session_rate-140000.client.jsonl', 'session_rate-140000.client.log']}
- kernel session_rate 121000 (vcpu, repeat 2): exit codes {'client': -9, 'server': 1}, NOT 0 or 1: {'client': -9}, failed {}, server ListenOverflows 0 ListenDrops 0, runner error: the client process died from signal 9, logs {'server': ['session_rate-121000.r2.server.jsonl', 'session_rate-121000.r2.server.log'], 'client': ['session_rate-121000.r2.client.jsonl', 'session_rate-121000.r2.client.log']}
- kernel session_rate 127000 (vcpu, repeat 2): exit codes {'client': -9, 'server': 1}, NOT 0 or 1: {'client': -9}, failed {}, server ListenOverflows 0 ListenDrops 0, runner error: the client process died from signal 9, logs {'server': ['session_rate-127000.r2.server.jsonl', 'session_rate-127000.r2.server.log'], 'client': ['session_rate-127000.r2.client.jsonl', 'session_rate-127000.r2.client.log']}
- kernel session_rate 133000 (vcpu, repeat 2): exit codes {'client': 1, 'server': -9}, NOT 0 or 1: {'server': -9}, failed {'connect_refused': 271569, 'internal': 414605, 'peer_closed': 7753, 'unexpected_reset': 118072}, server ListenOverflows 597206 ListenDrops 597206, runner error: the server ended before the client did, so late connects had no listener; the server process died from signal 9, logs {'server': ['session_rate-133000.r2.server.jsonl', 'session_rate-133000.r2.server.log'], 'client': ['session_rate-133000.r2.client.jsonl', 'session_rate-133000.r2.client.log']}
- kernel session_rate 140000 (vcpu, repeat 2): exit codes {'client': 1, 'server': -9}, NOT 0 or 1: {'server': -9}, failed {'connect_refused': 471904, 'internal': 401767, 'peer_closed': 2516, 'unexpected_reset': 127429}, server ListenOverflows 715188 ListenDrops 715188, runner error: the server ended before the client did, so late connects had no listener; the server process died from signal 9, logs {'server': ['session_rate-140000.r2.server.jsonl', 'session_rate-140000.r2.server.log'], 'client': ['session_rate-140000.r2.client.jsonl', 'session_rate-140000.r2.client.log']}
- kernel session_rate 127000 (vcpu, repeat 3): exit codes {'client': -9, 'server': 1}, NOT 0 or 1: {'client': -9}, failed {}, server ListenOverflows 0 ListenDrops 0, runner error: the client process died from signal 9, logs {'server': ['session_rate-127000.r3.server.jsonl', 'session_rate-127000.r3.server.log'], 'client': ['session_rate-127000.r3.client.jsonl', 'session_rate-127000.r3.client.log']}
- kernel session_rate 133000 (vcpu, repeat 3): exit codes {'client': -9, 'server': 1}, NOT 0 or 1: {'client': -9}, failed {}, server ListenOverflows 0 ListenDrops 0, runner error: the client process died from signal 9, logs {'server': ['session_rate-133000.r3.server.jsonl', 'session_rate-133000.r3.server.log'], 'client': ['session_rate-133000.r3.client.jsonl', 'session_rate-133000.r3.client.log']}
- kernel session_rate 140000 (vcpu, repeat 3): exit codes {'client': 1, 'server': -9}, NOT 0 or 1: {'server': -9}, failed {'connect_refused': 492051, 'internal': 394203, 'peer_closed': 1994, 'unexpected_reset': 128719}, server ListenOverflows 661807 ListenDrops 661807, runner error: the server ended before the client did, so late connects had no listener; the server process died from signal 9, logs {'server': ['session_rate-140000.r3.server.jsonl', 'session_rate-140000.r3.server.log'], 'client': ['session_rate-140000.r3.client.jsonl', 'session_rate-140000.r3.client.log']}

## Datapath lanes (AF_XDP)

- No lane line in the agent log.

## Receive queues of each port while the agent runs

- No port was bound by the agent (the kernel backend binds none).

## Memory guard

- kernel session_rate 105000: server: ceiling 336125 session sides of 20 KiB (budget 6564 MiB of 15298 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336125 session sides of 20 KiB (budget 6564 MiB of 15298 MiB available), peak live 1850, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5390 probes, least available 15175 MiB; client: ceiling 336097 session sides of 20 KiB (budget 6564 MiB of 15296 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336097 session sides of 20 KiB (budget 6564 MiB of 15296 MiB available), peak live 1792, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 1477 probes, least available 15175 MiB
- kernel session_rate 110000: server: ceiling 335896 session sides of 20 KiB (budget 6560 MiB of 15287 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335896 session sides of 20 KiB (budget 6560 MiB of 15287 MiB available), peak live 99014, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5377 probes, least available 9125 MiB; client: ceiling 335888 session sides of 20 KiB (budget 6560 MiB of 15287 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335888 session sides of 20 KiB (budget 6560 MiB of 15287 MiB available), peak live 98991, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 1523 probes, least available 9125 MiB
- kernel session_rate 115000: server: ceiling 334820 session sides of 20 KiB (budget 6539 MiB of 15239 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 334820 session sides of 20 KiB (budget 6539 MiB of 15239 MiB available), peak live 448, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5386 probes, least available 15202 MiB; client: ceiling 334820 session sides of 20 KiB (budget 6539 MiB of 15239 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 334820 session sides of 20 KiB (budget 6539 MiB of 15239 MiB available), peak live 412, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 1473 probes, least available 15202 MiB
- kernel session_rate 121000: server: ceiling 335416 session sides of 20 KiB (budget 6551 MiB of 15266 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it; client: ceiling 335377 session sides of 20 KiB (budget 6550 MiB of 15264 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335377 session sides of 20 KiB (budget 6550 MiB of 15264 MiB available), peak live 277432, refused 141377 (ceiling 0, memory pressure 141377, of them accepts 0, never started 0), 1614 probes, least available 447 MiB | refused 141377 session sides, so the verdict is fail whatever the criteria say
- kernel session_rate 127000: server: ceiling 336149 session sides of 20 KiB (budget 6565 MiB of 15299 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336149 session sides of 20 KiB (budget 6565 MiB of 15299 MiB available), peak live 272572, refused 795 (ceiling 0, memory pressure 795, of them accepts 795, never started 0), 5343 probes, least available 182 MiB | refused 795 session sides, so the verdict is fail whatever the criteria say; client: ceiling 336039 session sides of 20 KiB (budget 6563 MiB of 15294 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it
- kernel session_rate 133000: server: ceiling 336162 session sides of 20 KiB (budget 6565 MiB of 15299 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336162 session sides of 20 KiB (budget 6565 MiB of 15299 MiB available), peak live 281526, refused 970 (ceiling 0, memory pressure 970, of them accepts 970, never started 0), 5348 probes, least available 358 MiB | refused 970 session sides, so the verdict is fail whatever the criteria say; client: ceiling 336013 session sides of 20 KiB (budget 6562 MiB of 15293 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it
- kernel session_rate 140000: server: ceiling 335843 session sides of 20 KiB (budget 6559 MiB of 15285 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335843 session sides of 20 KiB (budget 6559 MiB of 15285 MiB available), peak live 286938, refused 207 (ceiling 0, memory pressure 207, of them accepts 207, never started 0), 5293 probes, least available 418 MiB | refused 207 session sides, so the verdict is fail whatever the criteria say; client: ceiling 335777 session sides of 20 KiB (budget 6558 MiB of 15282 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it
- kernel session_rate 105000 repeat 2: server: ceiling 335818 session sides of 20 KiB (budget 6558 MiB of 15284 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335818 session sides of 20 KiB (budget 6558 MiB of 15284 MiB available), peak live 1776, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5389 probes, least available 15174 MiB; client: ceiling 335802 session sides of 20 KiB (budget 6558 MiB of 15283 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335802 session sides of 20 KiB (budget 6558 MiB of 15283 MiB available), peak live 1606, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 1475 probes, least available 15174 MiB
- kernel session_rate 110000 repeat 2: server: ceiling 336318 session sides of 20 KiB (budget 6568 MiB of 15306 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336318 session sides of 20 KiB (budget 6568 MiB of 15306 MiB available), peak live 113077, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5381 probes, least available 8313 MiB; client: ceiling 336306 session sides of 20 KiB (budget 6568 MiB of 15306 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336306 session sides of 20 KiB (budget 6568 MiB of 15306 MiB available), peak live 113031, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 1533 probes, least available 8313 MiB
- kernel session_rate 115000 repeat 2: server: ceiling 335988 session sides of 20 KiB (budget 6562 MiB of 15292 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335988 session sides of 20 KiB (budget 6562 MiB of 15292 MiB available), peak live 257397, refused 27 (ceiling 0, memory pressure 27, of them accepts 27, never started 0), 5378 probes, least available 498 MiB | refused 27 session sides, so the verdict is fail whatever the criteria say; client: ceiling 335949 session sides of 20 KiB (budget 6561 MiB of 15290 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335949 session sides of 20 KiB (budget 6561 MiB of 15290 MiB available), peak live 257364, refused 182152 (ceiling 0, memory pressure 182152, of them accepts 0, never started 0), 1556 probes, least available 499 MiB | refused 182152 session sides, so the verdict is fail whatever the criteria say
- kernel session_rate 121000 repeat 2: server: ceiling 335731 session sides of 20 KiB (budget 6557 MiB of 15280 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335731 session sides of 20 KiB (budget 6557 MiB of 15280 MiB available), peak live 263047, refused 98 (ceiling 0, memory pressure 98, of them accepts 98, never started 0), 5353 probes, least available 388 MiB | refused 98 session sides, so the verdict is fail whatever the criteria say; client: ceiling 335686 session sides of 20 KiB (budget 6556 MiB of 15278 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it
- kernel session_rate 127000 repeat 2: server: ceiling 334595 session sides of 20 KiB (budget 6535 MiB of 15229 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 334595 session sides of 20 KiB (budget 6535 MiB of 15229 MiB available), peak live 273881, refused 75 (ceiling 0, memory pressure 75, of them accepts 75, never started 0), 4900 probes, least available 313 MiB | refused 75 session sides, so the verdict is fail whatever the criteria say; client: ceiling 334540 session sides of 20 KiB (budget 6533 MiB of 15227 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it
- kernel session_rate 133000 repeat 2: server: ceiling 335754 session sides of 20 KiB (budget 6557 MiB of 15281 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it; client: ceiling 335709 session sides of 20 KiB (budget 6556 MiB of 15279 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335709 session sides of 20 KiB (budget 6556 MiB of 15279 MiB available), peak live 335709, refused 414605 (ceiling 316226, memory pressure 98379, of them accepts 0, never started 0), 1514 probes, least available 420 MiB | refused 414605 session sides, so the verdict is fail whatever the criteria say
- kernel session_rate 140000 repeat 2: server: ceiling 336434 session sides of 20 KiB (budget 6570 MiB of 15311 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it; client: ceiling 336316 session sides of 20 KiB (budget 6568 MiB of 15306 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336316 session sides of 20 KiB (budget 6568 MiB of 15306 MiB available), peak live 336316, refused 401767 (ceiling 297841, memory pressure 103926, of them accepts 0, never started 0), 1426 probes, least available 472 MiB | refused 401767 session sides, so the verdict is fail whatever the criteria say
- kernel session_rate 105000 repeat 3: server: ceiling 335439 session sides of 20 KiB (budget 6551 MiB of 15267 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335439 session sides of 20 KiB (budget 6551 MiB of 15267 MiB available), peak live 143903, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5381 probes, least available 6132 MiB; client: ceiling 335455 session sides of 20 KiB (budget 6551 MiB of 15268 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335455 session sides of 20 KiB (budget 6551 MiB of 15268 MiB available), peak live 143829, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 1603 probes, least available 6132 MiB
- kernel session_rate 110000 repeat 3: server: ceiling 335910 session sides of 20 KiB (budget 6560 MiB of 15288 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335910 session sides of 20 KiB (budget 6560 MiB of 15288 MiB available), peak live 93521, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5382 probes, least available 9584 MiB; client: ceiling 335866 session sides of 20 KiB (budget 6559 MiB of 15286 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335866 session sides of 20 KiB (budget 6559 MiB of 15286 MiB available), peak live 93516, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 1510 probes, least available 9584 MiB
- kernel session_rate 115000 repeat 3: server: ceiling 335686 session sides of 20 KiB (budget 6556 MiB of 15278 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335686 session sides of 20 KiB (budget 6556 MiB of 15278 MiB available), peak live 257996, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5375 probes, least available 478 MiB; client: ceiling 335681 session sides of 20 KiB (budget 6556 MiB of 15278 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335681 session sides of 20 KiB (budget 6556 MiB of 15278 MiB available), peak live 258038, refused 293015 (ceiling 0, memory pressure 293015, of them accepts 0, never started 0), 1486 probes, least available 462 MiB | refused 293015 session sides, so the verdict is fail whatever the criteria say
- kernel session_rate 121000 repeat 3: server: ceiling 336071 session sides of 20 KiB (budget 6563 MiB of 15295 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336071 session sides of 20 KiB (budget 6563 MiB of 15295 MiB available), peak live 3596, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 5380 probes, least available 15012 MiB; client: ceiling 336029 session sides of 20 KiB (budget 6563 MiB of 15293 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336029 session sides of 20 KiB (budget 6563 MiB of 15293 MiB available), peak live 3570, refused 0 (ceiling 0, memory pressure 0, of them accepts 0, never started 0), 1465 probes, least available 15012 MiB
- kernel session_rate 127000 repeat 3: server: ceiling 336825 session sides of 20 KiB (budget 6578 MiB of 15329 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 336825 session sides of 20 KiB (budget 6578 MiB of 15329 MiB available), peak live 272524, refused 677 (ceiling 0, memory pressure 677, of them accepts 677, never started 0), 5346 probes, least available 341 MiB | refused 677 session sides, so the verdict is fail whatever the criteria say; client: ceiling 336780 session sides of 20 KiB (budget 6577 MiB of 15327 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it
- kernel session_rate 133000 repeat 3: server: ceiling 334388 session sides of 20 KiB (budget 6531 MiB of 15220 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 334388 session sides of 20 KiB (budget 6531 MiB of 15220 MiB available), peak live 280041, refused 64 (ceiling 0, memory pressure 64, of them accepts 64, never started 0), 5316 probes, least available 407 MiB | refused 64 session sides, so the verdict is fail whatever the criteria say; client: ceiling 334383 session sides of 20 KiB (budget 6530 MiB of 15220 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it
- kernel session_rate 140000 repeat 3: server: ceiling 335061 session sides of 20 KiB (budget 6544 MiB of 15250 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it; client: ceiling 335014 session sides of 20 KiB (budget 6543 MiB of 15248 MiB available, half of the budget because this process runs one side); --memory-limit SIZE or off changes it | ceiling 335014 session sides of 20 KiB (budget 6543 MiB of 15248 MiB available), peak live 335014, refused 394203 (ceiling 287825, memory pressure 106378, of them accepts 0, never started 0), 1437 probes, least available 435 MiB | refused 394203 session sides, so the verdict is fail whatever the criteria say

## Memory per held session side

Per level: the memory available at the start, less the least available, over the peak live sides, all from the guard lines (the guard reads whole MiB, and the figure includes whatever else grew in the guest during the level; bug 765). A level with `memory bound` had a guard refuse a session or never start one: it measured the memory of the guest, is never sustained, and is no result for TRN-31 (bug 759). The guard lines of each process are in the result documents under `memory_guard_by_side`.

| Backend | Level | Peak live sides | Available at start (MiB) | Least available (MiB) | KiB per side | Refused | Memory bound |
|---|---|---|---|---|---|---|---|
| kernel | session_rate 105000 | 3,642 | 15,298 | 15,175 | 34.6 | 0 | no |
| kernel | session_rate 110000 | 198,005 | 15,287 | 9,125 | 31.9 | 0 | no |
| kernel | session_rate 115000 | 860 | 15,239 | 15,202 | 44.1 | 0 | no |
| kernel | session_rate 121000 | 277,432 | 15,264 | 447 | 54.7 | 141,377 | memory bound |
| kernel | session_rate 127000 | 272,572 | 15,299 | 182 | 56.8 | 795 | memory bound |
| kernel | session_rate 133000 | 281,526 | 15,299 | 358 | 54.3 | 970 | memory bound |
| kernel | session_rate 140000 | 286,938 | 15,285 | 418 | 53.1 | 207 | memory bound |
| kernel | session_rate 105000 repeat 2 | 3,382 | 15,284 | 15,174 | 33.3 | 0 | no |
| kernel | session_rate 110000 repeat 2 | 226,108 | 15,306 | 8,313 | 31.7 | 0 | no |
| kernel | session_rate 115000 repeat 2 | 514,761 | 15,292 | 498 | 29.4 | 182,179 | memory bound |
| kernel | session_rate 121000 repeat 2 | 263,047 | 15,280 | 388 | 58.0 | 98 | memory bound |
| kernel | session_rate 127000 repeat 2 | 273,881 | 15,229 | 313 | 55.8 | 75 | memory bound |
| kernel | session_rate 133000 repeat 2 | 335,709 | 15,279 | 420 | 45.3 | 414,605 | memory bound |
| kernel | session_rate 140000 repeat 2 | 336,316 | 15,306 | 472 | 45.2 | 401,767 | memory bound |
| kernel | session_rate 105000 repeat 3 | 287,732 | 15,268 | 6,132 | 32.5 | 0 | no |
| kernel | session_rate 110000 repeat 3 | 187,037 | 15,288 | 9,584 | 31.2 | 0 | no |
| kernel | session_rate 115000 repeat 3 | 516,034 | 15,278 | 462 | 29.4 | 293,015 | memory bound |
| kernel | session_rate 121000 repeat 3 | 7,166 | 15,295 | 15,012 | 40.4 | 0 | no |
| kernel | session_rate 127000 repeat 3 | 272,524 | 15,329 | 341 | 56.3 | 677 | memory bound |
| kernel | session_rate 133000 repeat 3 | 280,041 | 15,220 | 407 | 54.2 | 64 | memory bound |
| kernel | session_rate 140000 repeat 3 | 335,014 | 15,248 | 435 | 45.3 | 394,203 | memory bound |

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

- kernel session_rate 105000: load 0.91, guest CPU busy 18.0%, steal 0.0%, passed True
- kernel session_rate 110000: load 1.88, guest CPU busy 22.8%, steal 0.0%, passed True
- kernel session_rate 115000: load 1.53, guest CPU busy 19.6%, steal 0.0%, passed True
- kernel session_rate 121000: load 3.72, guest CPU busy 76.5%, steal 0.1%, passed False
- kernel session_rate 127000: load 3.26, guest CPU busy 22.7%, steal 0.0%, passed False
- kernel session_rate 133000: load 2.1, guest CPU busy 18.6%, steal 0.0%, passed False
- kernel session_rate 140000: load 1.6, guest CPU busy 18.1%, steal 0.0%, passed False
- kernel session_rate 105000 repeat 2: load 1.63, guest CPU busy 18.1%, steal 0.0%, passed True
- kernel session_rate 110000 repeat 2: load 1.56, guest CPU busy 23.3%, steal 0.0%, passed True
- kernel session_rate 115000 repeat 2: load 2.14, guest CPU busy 25.5%, steal 0.0%, passed False
- kernel session_rate 121000 repeat 2: load 2.11, guest CPU busy 22.5%, steal 0.0%, passed False
- kernel session_rate 127000 repeat 2: load 3.02, guest CPU busy 28.3%, steal 0.0%, passed False
- kernel session_rate 133000 repeat 2: load 6.02, guest CPU busy 82.1%, steal 0.0%, passed False
- kernel session_rate 140000 repeat 2: load 6.61, guest CPU busy 76.8%, steal 0.0%, passed False
- kernel session_rate 105000 repeat 3: load 3.88, guest CPU busy 25.0%, steal 0.0%, passed False
- kernel session_rate 110000 repeat 3: load 2.8, guest CPU busy 22.6%, steal 0.0%, passed True
- kernel session_rate 115000 repeat 3: load 2.45, guest CPU busy 24.4%, steal 0.0%, passed False
- kernel session_rate 121000 repeat 3: load 2.14, guest CPU busy 21.2%, steal 0.0%, passed True
- kernel session_rate 127000 repeat 3: load 2.15, guest CPU busy 22.3%, steal 0.1%, passed False
- kernel session_rate 133000 repeat 3: load 2.04, guest CPU busy 18.7%, steal 0.0%, passed False
- kernel session_rate 140000 repeat 3: load 3.22, guest CPU busy 76.8%, steal 0.0%, passed False

Another workload shares the physical host without a cpuset. A guest sees that load only as steal time and as a slower run, so read a high steal percentage as a noisy run.
