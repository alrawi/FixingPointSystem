# Gate 3 report

**Stages multiagent, images, ui, t1: PASS**

A gate result needs all four stages at one commit, multiagent, images and ui from one workflow run, and the gate profile of the t1 stage on the reference host that the plan names, with 16 vCPUs under KVM. The plan names fps-qa06.

## Stage multiagent

Ran on: workflow run 51397761896, attempt 1, runner image ubuntu24 20261129.29.1

| Check | Measured | Rule | Result |
|---|---|---|---|
| Run completed and passed | state completed, verdict passed, degraded false, 3 agents in the run, agent x86_64 static musl, allocator jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms | completed, passed, not degraded, 3 agents, with a report | pass |
| Agent gate3-a attempted sessions | 728 sessions | a final counter snapshot with attempted sessions | pass |
| Agent gate3-b attempted sessions | 665 sessions | a final counter snapshot with attempted sessions | pass |
| Agent gate3-c attempted sessions | 721 sessions | a final counter snapshot with attempted sessions | pass |
| Total sessions_attempted equals the agents | run 2114, agents 728 + 665 + 721 = 2114 | equal to the sum of the final counters of the three agents | pass |
| Total sessions_succeeded equals the agents | run 2114, agents 728 + 665 + 721 = 2114 | equal to the sum of the final counters of the three agents | pass |
| Total sessions_failed equals the agents | run 0, agents 0 + 0 + 0 = 0 | equal to the sum of the final counters of the three agents | pass |
| Total bytes_tx equals the agents | run 499180, agents 160865 + 158913 + 179402 = 499180 | equal to the sum of the final counters of the three agents | pass |
| Total bytes_rx equals the agents | run 14007364, agents 4462001 + 4457819 + 5087544 = 14007364 | equal to the sum of the final counters of the three agents | pass |
| Capture of gate3-a | dns 332 of 333, http1 395 of 395 | 99% to 100% of the sessions that the agent attempted, per application | pass |
| Capture of gate3-b | dns 262 of 262, http1 403 of 403 | 99% to 100% of the sessions that the agent attempted, per application | pass |
| Capture of gate3-c | dns 287 of 287, http1 434 of 434 | 99% to 100% of the sessions that the agent attempted, per application | pass |
| Every agent runs the hosts of its own slices | gate3-a 48 addresses, gate3-b 48 addresses, gate3-c 48 addresses, 0 shared | each capture holds addresses, and no two captures share one | pass |
| Agents gate3-a and gate3-b are not in step | median distance 656.5 ms of 395 starts, mean gap 61.3 ms, ratio 10.71 | the median distance of the n-th TCP connection starts, counted from the first of each capture, at least the mean gap of gate3-a | pass |
| Agents gate3-a and gate3-c are not in step | median distance 1369.9 ms of 395 starts, mean gap 61.3 ms, ratio 22.34 | the median distance of the n-th TCP connection starts, counted from the first of each capture, at least the mean gap of gate3-a | pass |
| Agents gate3-b and gate3-c are not in step | median distance 766.4 ms of 403 starts, mean gap 60.8 ms, ratio 12.60 | the median distance of the n-th TCP connection starts, counted from the first of each capture, at least the mean gap of gate3-b | pass |
| No two agents sent the same final counters | 3 different sets of counters | the final counters of this run of the three agents all differ | pass |

Each agent runs both sides of its own slices inside its namespace. No session crosses from one agent to another, and no device under test is between them. The stage shows that one run splits over three real agents and that their counters add up.

The check that two agents are not in step compares the n-th TCP connection starts of their captures with the mean gap of the first agent. The rule holds for equal shares, which test-config.yaml gives.

| Context | Value |
|---|---|
| agent_allocator | jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms |
| agent_target | x86_64 static musl |
| agents | ['gate3-a', 'gate3-b', 'gate3-c'] |
| commit | 5154aee |
| rate | 90 |
| run_id | run_4d6c471d9d7c8e099ef60ea5 |
| run_state | completed |
| steady_s | 20 |

## Stage images

Ran on: workflow run 51397761896, attempt 1, runner image ubuntu24 20261129.29.1

| Check | Measured | Rule | Result |
|---|---|---|---|
| SHA256SUMS verifies | 4 of 4 listed files OK | raw, vhdx, vhd, and ova listed, and sha256sum -c passes | pass |
| Boot qcow2 | RESULT PASS, 77 PASS lines, 0 FAIL lines, overlay on qcow2 | RESULT PASS with no FAIL line, through an overlay on qcow2 | pass |
| Unattended run qcow2 | state completed, verdict passed, succeeded * 557, dns 208, http1 349 | completed, passed, and every application succeeded at least once | pass |
| Boot raw | RESULT PASS, 77 PASS lines, 0 FAIL lines, overlay on raw | RESULT PASS with no FAIL line, through an overlay on raw | pass |
| Unattended run raw | state completed, verdict passed, succeeded * 557, dns 208, http1 349 | completed, passed, and every application succeeded at least once | pass |
| Boot vhdx | RESULT PASS, 77 PASS lines, 0 FAIL lines, overlay on vhdx | RESULT PASS with no FAIL line, through an overlay on vhdx | pass |
| Unattended run vhdx | state completed, verdict passed, succeeded * 557, dns 208, http1 349 | completed, passed, and every application succeeded at least once | pass |
| Boot vhd | RESULT PASS, 77 PASS lines, 0 FAIL lines, overlay on vpc | RESULT PASS with no FAIL line, through an overlay on vpc | pass |
| Unattended run vhd | state completed, verdict passed, succeeded * 557, dns 208, http1 349 | completed, passed, and every application succeeded at least once | pass |
| Boot ova | RESULT PASS, 77 PASS lines, 0 FAIL lines, overlay on vmdk | RESULT PASS with no FAIL line, through an overlay on vmdk | pass |
| Unattended run ova | state completed, verdict passed, succeeded * 557, dns 208, http1 349 | completed, passed, and every application succeeded at least once | pass |

Accelerator kvm. No format was booted on Hyper-V, VMware, or Azure.

| Format | Disk file | Bytes | Overlay backing format |
|---|---|---|---|
| qcow2 | fps-base.qcow2 | 796327936 | qcow2 |
| raw | fps-base.raw | 8589934592 | raw |
| vhdx | fps-base.vhdx | 2810183680 | vhdx |
| vhd | fps-base.vhd | 8589935104 | vpc |
| ova | fps-base.vmdk | 763804672 | vmdk |

| Context | Value |
|---|---|
| accelerator | kvm |
| built_by_stage | yes |
| commit | 5154aee |
| image_sha256 | 96ae24c6b646b173f3566b446cc17f6d713d3f5dd84436cecc3d3f6e672748b3 |
| sha256sum_exit | 0 |

## Stage ui

Ran on: workflow run 51397761896, attempt 1, runner image ubuntu24 20261129.29.1

| Check | Measured | Rule | Result |
|---|---|---|---|
| Every listed test ran and passed | 14 of 14 listed tests passed, 0 failed, 0 did not run, 0 errors | every test of playwright --list ran and passed, and Playwright exited 0 | pass |
| No test skipped | 0 skipped | 0 skipped | pass |
| Chromium without retries | projects chromium, retries 0 | the project chromium only, with retries 0 | pass |

| Test | Passed |
|---|---|
| chromium > agents.spec.ts > lists the agents that registered over gRPC and their ports | yes |
| chromium > agents.spec.ts > reserves and releases an agent, and the controller keeps the reservation | yes |
| chromium > configurations.spec.ts > a configuration that the controller stored keeps its values in the form | yes |
| chromium > configurations.spec.ts > creates, validates, saves, and lists a configuration | yes |
| chromium > configurations.spec.ts > shows the findings of the controller next to the field | yes |
| chromium > reports.spec.ts > compares the passing run with the failing run | yes |
| chromium > reports.spec.ts > opens a report from the list of runs and the live view | yes |
| chromium > reports.spec.ts > shows the report of a run that failed a criterion | yes |
| chromium > reports.spec.ts > shows the report of a run that passed | yes |
| chromium > runs.spec.ts > offers the agents of the controller and starts only with a configuration | yes |
| chromium > runs.spec.ts > opens a run that started elsewhere in the middle of its life | yes |
| chromium > runs.spec.ts > reports a run that does not exist | yes |
| chromium > runs.spec.ts > starts a run, follows its live metrics, and sees it complete | yes |
| chromium > runs.spec.ts > stops a run before the fake agent ends it | yes |

| Context | Value |
|---|---|
| commit | 5154aee |
| playwright_exit | 0 |

## Stage t1

Ran on: host fps-qa06

| Check | Measured | Rule | Result |
|---|---|---|---|
| Host, commit and agent recorded | all recorded | host name, vCPUs, hypervisor, memory, kernel, ports, commit, agent sha256 | pass |
| Stage ran to its end with one agent | ended, agent and commit unchanged | the agent sha256 and the commit at the end are those of the start | pass |
| Every run is accounted for | 13 run directories, 13 listed | every run directory is listed, every listed run has one, none unplanned, and a planned warm up run ran once | pass |
| Throughput run 1 | 17.92 Gbit/s (16 flows 15.32, 64 flows 17.91, 256 flows 17.92) | at least 10 Gbit/s, no failed session and no frame dropped between lanes at ANY level of the ladder (stricter than the row of bench/qa06), as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| Throughput run 2 | 17.98 Gbit/s (16 flows 15.16, 64 flows 17.93, 256 flows 17.98) | at least 10 Gbit/s, no failed session and no frame dropped between lanes at ANY level of the ladder (stricter than the row of bench/qa06), as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| Throughput run 3 | 17.85 Gbit/s (16 flows 15.19, 64 flows 17.85, 256 flows 17.85) | at least 10 Gbit/s, no failed session and no frame dropped between lanes at ANY level of the ladder (stricter than the row of bench/qa06), as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| HTTP/1.1 figure of Throughput recorded | 9.41 Gbit/s (16 flows 9.38, 64 flows 9.41, 256 flows 9.40) | recorded with the HTTP/1.1 scenario; the value has no bar | pass |
| New sessions per second run 1 | 100,040 sessions/s of 100,000 offered, 120 s, failed 0.000%, started 100.0% | 100,000 sessions/s held for 120 s (round 5) and not offer bound, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| New sessions per second run 2 | 100,037 sessions/s of 100,000 offered, 120 s, failed 0.000%, started 100.0% | 100,000 sessions/s held for 120 s (round 5) and not offer bound, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| New sessions per second run 3 | 100,038 sessions/s of 100,000 offered, 120 s, failed 0.000%, started 100.0% | 100,000 sessions/s held for 120 s (round 5) and not offer bound, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| New sessions per second run 4 | 99,996 sessions/s of 100,000 offered, 600 s, failed 0.000%, started 100.0% | 100,000 sessions/s held for 600 s (round 5) and not offer bound, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| HTTP/1.1 figure of New sessions per second recorded | 100,040 sessions/s of 100,000 offered, 120 s, failed 0.000%, started 100.0% | recorded with the HTTP/1.1 scenario; the value has no bar | pass |
| Concurrent sessions run 1 | held_low 2,000,000 of 2,000,000, started 100.0%, failed 0.000% | held_low at least 1,998,000, at most 0.1% failed, not offer bound, no memory guard refusal, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| Concurrent sessions run 2 | held_low 2,000,000 of 2,000,000, started 100.0%, failed 0.000% | held_low at least 1,998,000, at most 0.1% failed, not offer bound, no memory guard refusal, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |
| Concurrent sessions run 3 | held_low 2,000,000 of 2,000,000, started 100.0%, failed 0.000% | held_low at least 1,998,000, at most 0.1% failed, not offer bound, no memory guard refusal, as bench/qa06 reads it, no signal exit, no agent flag, not void | pass |

- Agent: x86_64 static musl, allocator jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms.
- Throughput counts both directions added, and the ports run at 10G.
- Every row is measured with the scenarios of bench/qa06, which send fill bytes over TCP and no HTTP/1.1 message, where the specification says cleartext HTTP/1.1.
- The HTTP/1.1 figure of throughput carries its data in one direction (a 1 MiB response to a short request), where the row adds both; on 10G ports it cannot read above about 10 Gbit/s.
- A hold run that is offer bound fails, which is stricter than round 5 of QA-06.
- One agent carries both sides.
- A concurrency level opens at 100,000 sessions a second.

### Throughput

| Run | Scenario | Variables | Measured | Bar |
|---|---|---|---|---|
| throughput-1 | bench/qa06 bulk | server_port=9101, bytes=1048576 | 17.92 Gbit/s (16 flows 15.32, 64 flows 17.91, 256 flows 17.92) | pass |
| throughput-2 | bench/qa06 bulk | server_port=9101, bytes=1048576 | 17.98 Gbit/s (16 flows 15.16, 64 flows 17.93, 256 flows 17.98) | pass |
| throughput-3 | bench/qa06 bulk | server_port=9101, bytes=1048576 | 17.85 Gbit/s (16 flows 15.19, 64 flows 17.85, 256 flows 17.85) | pass |
| throughput-http-1 | modules/http1 single_fetch | server_port=9101, body_size=1048576 | 9.41 Gbit/s (16 flows 9.38, 64 flows 9.41, 256 flows 9.40) | none, a figure |

### New sessions per second

| Run | Scenario | Variables | Measured | Bar |
|---|---|---|---|---|
| session_rate-1 | bench/qa06 tiny | server_port=9102 | 100,040 sessions/s of 100,000 offered, 120 s, failed 0.000%, started 100.0% | pass |
| session_rate-2 | bench/qa06 tiny | server_port=9102 | 100,037 sessions/s of 100,000 offered, 120 s, failed 0.000%, started 100.0% | pass |
| session_rate-3 | bench/qa06 tiny | server_port=9102 | 100,038 sessions/s of 100,000 offered, 120 s, failed 0.000%, started 100.0% | pass |
| session_rate-4 | bench/qa06 tiny | server_port=9102 | 99,996 sessions/s of 100,000 offered, 600 s, failed 0.000%, started 100.0% | pass |
| session_rate-http-1 | modules/http1 single_fetch | server_port=9102, body_size=64 | 100,040 sessions/s of 100,000 offered, 120 s, failed 0.000%, started 100.0% | none, a figure |

### Concurrent sessions

| Run | Scenario | Variables | Measured | Bar |
|---|---|---|---|---|
| concurrency-1 | bench/qa06 hold | server_port=9103, hold_ms=80000 | held_low 2,000,000 of 2,000,000, started 100.0%, failed 0.000% | pass |
| concurrency-2 | bench/qa06 hold | server_port=9103, hold_ms=80000 | held_low 2,000,000 of 2,000,000, started 100.0%, failed 0.000% | pass |
| concurrency-3 | bench/qa06 hold | server_port=9103, hold_ms=80000 | held_low 2,000,000 of 2,000,000, started 100.0%, failed 0.000% | pass |

HTTP/1.1 figure: No scenario of the http1 module fits: none keeps a session open for a set time. keepalive_browse and http10_keepalive pause for milliseconds between requests and keep sending them.

### Warm up run, discarded

This run is there because in the rehearsal and in the trial of 2026-12-22 the first level of the first run was slower (9.84 and 10.13 Gbit/s against 16.6 to 16.9 later). No row reads it and its result changes no verdict.

| Run | Measured | Exit | Failed sessions | Dropped between lanes | Use |
|---|---|---|---|---|---|
| warmup | 7.99 Gbit/s at 16 flows | 0 | 0 | 0 | discarded |

### Every run and its steal

| Run | Attempt | Steal % | Void | Exit |
|---|---|---|---|---|
| warmup | 1 | 0.00 | no | 0 |
| throughput-1 | 1 | 0.02 | no | 0 |
| throughput-2 | 1 | 0.02 | no | 0 |
| throughput-3 | 1 | 0.02 | no | 0 |
| throughput-http-1 | 1 | 0.01 | no | 0 |
| session_rate-1 | 1 | 0.01 | no | 0 |
| session_rate-2 | 1 | 0.01 | no | 0 |
| session_rate-3 | 1 | 0.01 | no | 0 |
| session_rate-4 | 1 | 0.01 | no | 0 |
| session_rate-http-1 | 1 | 0.01 | no | 0 |
| concurrency-1 | 1 | 0.02 | no | 0 |
| concurrency-2 | 1 | 0.02 | no | 0 |
| concurrency-3 | 1 | 0.02 | no | 0 |

### Bound XDP modes

| Port | Interface | Attach | XDP driver mode | Zero copy queues |
|---|---|---|---|---|
| client0 | enp8s0np0 | native | XDP_MODE_ZERO_COPY | 16 of 16 |
| server0 | enp9s0np1 | native | XDP_MODE_ZERO_COPY | 16 of 16 |

| Context | Value |
|---|---|
| agent_allocator | jemalloc 5.3.0-1-ge13ca993e8ccb9ba9847cc330696e02839f328f7, dirty decay 10000 ms, muzzy decay 0 ms |
| agent_sha256 | d5554cee67c233edd292a90932569c692265d2aeff1978f7549c5e7d5189fb40 |
| agent_sha256_end | d5554cee67c233edd292a90932569c692265d2aeff1978f7549c5e7d5189fb40 |
| agent_target | x86_64 static musl |
| commit | 5154aeeeba797359d447479804203c67c1439433 |
| commit_end | 5154aeeeba797359d447479804203c67c1439433 |
| ended | 2026-12-23T18:29:13Z |
| expected_seconds | 1802 |
| hostname | fps-qa06 |
| hypervisor | kvm |
| kernel | 7.0.0-48-generic |
| memory_gib | 125.8 |
| ports | {'client': {'interface': 'enp8s0np0', 'speed_mbit': 10000}, 'server': {'interface': 'enp9s0np1', 'speed_mbit': 10000}} |
| profile | gate |
| started | 2026-12-23T18:02:07Z |
| vcpus | 16 |
