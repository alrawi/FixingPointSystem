NOT A GATE RESULT

# Gate 3 report

**Stages t1: PASS** (not run: multiagent, images, ui)

A gate result needs all four stages at one commit, multiagent, images and ui from one workflow run, and the gate profile of the t1 stage on the reference host that the plan names, with 16 vCPUs under KVM. The plan names fps-qa06.

## Stage t1

Ran on: host fps-qa06

| Check | Measured | Rule | Result |
|---|---|---|---|
| Host, commit and agent recorded | all recorded | host name, vCPUs, hypervisor, memory, kernel, ports, commit, agent sha256 | pass |
| Stage ran to its end with one agent | ended, agent and commit unchanged | the agent sha256 and the commit at the end are those of the start | pass |
| Every run is accounted for | 5 run directories, 5 listed | every run directory is listed, every listed run has one, none unplanned, and a planned warm up run ran once | pass |
| Throughput run 1 | 4.53 Gbit/s (16 flows 4.53) | no failed session and no frame dropped between lanes at ANY level of the ladder (stricter than the row of bench/qa06), as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| HTTP/1.1 figure of Throughput recorded | 4.52 Gbit/s (16 flows 4.52) | recorded with the HTTP/1.1 scenario; the value has no bar | pass |
| New sessions per second run 1 | 96 sessions/s of 100 offered, 10 s, failed 0.000%, started 98.9% | 100 sessions/s held for 10 s (round 5) and not offer bound, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| HTTP/1.1 figure of New sessions per second recorded | 97 sessions/s of 100 offered, 10 s, failed 0.000%, started 98.9% | recorded with the HTTP/1.1 scenario; the value has no bar | pass |
| Concurrent sessions run 1 | held_low 200 of 200, started 90.0%, failed 0.000% | held_low at least 200, at most 0.1% failed, not offer bound, no memory guard refusal, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |

- Agent: x86_64 static musl, allocator jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms.
- The small profile runs the smoke levels on a veth pair: no bar of tier T1 is judged, and throughput counts both directions.
- Every row is measured with the scenarios of bench/qa06, which send fill bytes over TCP and no HTTP/1.1 message, where the specification says cleartext HTTP/1.1.
- The HTTP/1.1 figure of throughput carries its data in one direction (a 1 MiB response to a short request), where the row adds both; on 10G ports it cannot read above about 10 Gbit/s.
- A hold run that is offer bound fails, which is stricter than round 5 of QA-06.
- One agent carries both sides.
- A concurrency level opens at 100,000 sessions a second.

### Throughput

| Run | Scenario | Variables | Measured | Bar |
|---|---|---|---|---|
| throughput-1 | bench/qa06 bulk | server_port=9101, bytes=1048576 | 4.53 Gbit/s (16 flows 4.53) | pass |
| throughput-http-1 | modules/http1 single_fetch | server_port=9101, body_size=1048576 | 4.52 Gbit/s (16 flows 4.52) | none, a figure |

### New sessions per second

| Run | Scenario | Variables | Measured | Bar |
|---|---|---|---|---|
| session_rate-1 | bench/qa06 tiny | server_port=9102 | 96 sessions/s of 100 offered, 10 s, failed 0.000%, started 98.9% | pass |
| session_rate-http-1 | modules/http1 single_fetch | server_port=9102, body_size=64 | 97 sessions/s of 100 offered, 10 s, failed 0.000%, started 98.9% | none, a figure |

### Concurrent sessions

| Run | Scenario | Variables | Measured | Bar |
|---|---|---|---|---|
| concurrency-1 | bench/qa06 hold | server_port=9103, hold_ms=13000 | held_low 200 of 200, started 90.0%, failed 0.000% | pass |

HTTP/1.1 figure: No scenario of the http1 module fits: none keeps a session open for a set time. keepalive_browse and http10_keepalive pause for milliseconds between requests and keep sending them.

### Every run and its steal

| Run | Attempt | Steal % | Void | Exit |
|---|---|---|---|---|
| throughput-1 | 1 | 0.11 | no | 0 |
| throughput-http-1 | 1 | 0.16 | no | 0 |
| session_rate-1 | 1 | 0.02 | no | 0 |
| session_rate-http-1 | 1 | 0.02 | no | 0 |
| concurrency-1 | 1 | 0.01 | no | 0 |

### Bound XDP modes

| Port | Interface | Attach | XDP driver mode | Zero copy queues |
|---|---|---|---|---|
| client0 | q6e1 | native | XDP_MODE_NATIVE | 0 of 1 |
| server0 | q6e2 | native | XDP_MODE_NATIVE | 0 of 1 |

| Context | Value |
|---|---|
| agent_allocator | jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms |
| agent_sha256 | d5554cee67c233edd292a90932569c692265d2aeff1978f7549c5e7d5189fb40 |
| agent_sha256_end | d5554cee67c233edd292a90932569c692265d2aeff1978f7549c5e7d5189fb40 |
| agent_target | x86_64 static musl |
| commit | 5154aeeeba797359d447479804203c67c1439433 |
| commit_end | 5154aeeeba797359d447479804203c67c1439433 |
| ended | 2026-12-23T18:02:07Z |
| expected_seconds | 155 |
| hostname | fps-qa06 |
| hypervisor | kvm |
| kernel | 7.0.0-48-generic |
| memory_gib | 125.8 |
| profile | small |
| started | 2026-12-23T18:00:43Z |
| vcpus | 16 |

NOT A GATE RESULT
