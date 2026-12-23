# Benchmarks

This page describes how we guard performance with recorded baselines. The directory [`bench/`](https://github.com/alrawi/FixingPointSystem/tree/main/bench) holds the comparison tool, one adapter per benchmark suite, and the reviewed baseline files. QA-03 created the directory and recorded the Spike S1 engine benchmark as the first baseline. The [README](https://github.com/alrawi/FixingPointSystem/blob/main/bench/README.md) gives the full file format and every command.

## How a comparison works

A suite writes its raw output in its own shape. An adapter converts that output into one document of the format `fps-bench/v1`, which maps metric names to values. `bench/compare.py` then reads a result document and a baseline document of the same suite and judges every baseline metric.

| Field of a baseline metric | Meaning |
|---|---|
| `better` | `higher` or `lower` is better |
| `tolerance` | Allowed worsening as a fraction of the baseline value, 10% when absent |
| `abs_tolerance` | Allowed worsening in the metric's own unit, for metrics whose baseline is zero |

A metric regresses when the result is worse than the baseline by more than `max(tolerance * abs(baseline), abs_tolerance)`. The policy lives only in the baseline, so a result file cannot loosen its own limits. A metric that the result lacks also fails the run. The tool exits with 0 on a pass, 1 on a regression, and 2 on an invalid input. With a 10% tolerance a 15% drop in session rate fails and a 5% drop passes, which is the acceptance test of QA-03.

## The S1 engine baseline

The file `bench/baselines/s1-engine-phase0-container.json` comes from the phase 0 run of `spikes/s1-engine/run-bench.sh` on a 2 vCPU Firecracker microVM (Intel Xeon at 2.10 GHz, Linux 6.18.44, rustc 1.97.0) on 2026-11-02. The adapter `bench/s1_adapter.py` emits 43 metrics from it.

The file `bench/baselines/s1-engine-owner-host.json` is the baseline of the nightly job. It comes from run 42231498234 of the `qa-bench` workflow on the owner host, an 8 vCPU Intel Core i7-8705G at 3.10 GHz with Linux 7.0.0-42 and rustc 1.99.1, on 2026-11-06, after the host was tuned as `bench/README.md` describes. On that host the interpreter keeps up with the hand written baseline for keepalive and connection rates (ratios 1.00 and 1.03), and reaches 0.52 of it for 1 MiB bodies, against 0.74 on the container.

| Metric family | Direction | Tolerance |
|---|---|---|
| Session rate and L7 throughput per run | higher | 10% |
| Session latency p50 per run | lower | 15% |
| Session latency p99 per run | lower | 25% |
| Failed sessions per run | lower | none |
| Interpreter over baseline session rate for keepalive, connection rate, and bulk | higher | 10% |

The three ratios are 0.959, 0.989, and 0.739, which match the 4.1%, 1.1%, and 26.1% overheads on the Spike S1 results page. The ratios depend less on the host than absolute rates, so they are the metrics that ENG-05 watches when it reruns the bulk workload against the 25% criterion. A unit test checks that the baseline equals the adapter output of the committed raw files.

## Where benchmarks run

The `test` job of the `qa-bench` workflow runs only the unit and component tests of `bench/`, on Python 3.10 and 3.12 on hosted runners, when `bench/`, the S1 results, or its own files change. It runs no benchmark, because shared runners are too noisy for a 10% tolerance.

The `nightly` job runs `make bench-s1 BENCH_COMPARE_ARGS=--require-same-host` every night at 02:17 UTC and on request, on a self hosted runner of the owner's Linux server with the labels `self-hosted`, `linux`, and `fps-bench` (decision D12 item 6). It compares the run with `bench/baselines/s1-engine-owner-host.json`, a baseline recorded on that same host, and uploads the log, the converted result, and the JSON report as the artifact `s1-nightly-<run id>`. While that baseline file does not exist, the job records a candidate and ends with a warning. A pull request then turns the candidate into the baseline. The host must not track loopback connections, because the suite fills the conntrack table within seconds otherwise, and section Tuning the host of `bench/README.md` shows the setup.

### Owner steps for the runner

The owner registers the runner, and the full steps are in the [README](https://github.com/alrawi/FixingPointSystem/blob/main/bench/README.md#registering-the-owner-host).

1. Install Rust, Python 3.10 or newer, `git`, `make`, and a C linker on the server, and create a dedicated user without sudo for the runner.
2. In Settings, Actions, Runners, choose New self-hosted runner, download the runner as that user, and run `./config.sh --url https://github.com/alrawi/FixingPointSystem --token <TOKEN> --name owner-host --labels fps-bench --unattended`.
3. Install it as a service with `sudo ./svc.sh install <user>` and `sudo ./svc.sh start`.
4. Run the workflow once from the Actions tab, download the candidate artifact, and open the pull request that records `s1-engine-owner-host.json` with the raw results.

### Security caveat

The repository is public, so a self hosted runner must never run a job for a pull request, in particular not for a fork, because the job would run foreign code on the owner's server. The `nightly` job therefore listens only to `schedule` and `workflow_dispatch` on `main`, and the setting "Require approval for all outside collaborators" stays on. Never add a pull request trigger to a job that selects `fps-bench`. The test job and every other job of the repository stay on hosted runners, so no pull request waits for the self hosted runner. The host tests of decision D13 run through the owner's relay and not through the runner, and no host test starts between 00:50 and 03:30 UTC, so they never overlap the nightly run ([Operations, Owner host](Operations.md#owner-host)).

## Refreshing a baseline

A baseline changes only in a reviewed pull request that names the host and explains the change. The author commits the raw results with `host.txt`, regenerates the baseline with the adapter instead of editing numbers, attaches the compare report, and adds a new file when the host changes. The README lists the six steps.

## The QA-06 suite

**The figures up to 2026-12-23 are of a glibc build of the agent and not of the build that ships** ([note](https://github.com/alrawi/FixingPointSystem/blob/main/bench/qa06/results/NOTE-2026-12-23-glibc-build.md)). Later results name the target and the allocator of their agent.

Since AGT-33 the suite and stage t1 of Gate 3 measure the agent that ships, the static musl build of `release.yml`, and no longer the glibc build of `cargo build --release`. Build it with `cargo build --release --locked --target x86_64-unknown-linux-musl -p fps-agent`, which is the default of `--agent`. The runner reads the target from the file of the agent and the allocator from its start line, and writes both as `agent` into the host record of each result file and into the summary. It warns for another target, and the gate profile of t1 refuses one. Result files from before have no such record and are read as before. Their figures are those of a glibc build, so do not read a difference between them and a later run as a change of the engine alone. The overload step takes `--overload-factor`, `--overload-seconds` and `--overload-after` (defaults 1.25, 2 and 60), and the summary names the values used.

The acceptance runs of AGT-33 compared the two builds on fps-qa06 on 2026-12-23 (AF_XDP, two 10G ports, three runs each, not a published result):

| Throughput, both directions | glibc build, system allocator | Shipped build: static musl, jemalloc |
|---|---|---|
| 16 flows | 16.80, 17.06, 16.68 Gbit/s | 14.98, 15.05, 15.00 Gbit/s |
| 64 flows | 17.62, 17.78, 17.78 | 17.91, 17.92, 17.89 |
| 256 flows | 17.79, 17.78, 17.89 | 17.88, 17.89, 17.87 |

The gap at 16 flows is the `memcpy` of musl, 24.5% of all samples there (AGT-34). About 17.9 Gbit/s looks like the limit of the ports, so a faster link may show it with more flows too.

QA-06 added `bench/qa06/`, the benchmark set for one KVM guest. `bench/qa06/run.sh OUTDIR` runs throughput, session rate, concurrency, and TLS through `fps-agent run` with the kernel backend and then the AF_XDP backend, each forced in the plan, on the two data ports `eth1` (client arm) and `eth2` (server arm) that an isolated L2 bridge joins. It records the host (kernel, CPU, vCPUs, NIC driver, queues, offloads, MTU, load average, steal time) and the XDP mode that the agent reports for each bound port, writes one `fps-bench/v1` file per backend, and prints a summary of kernel against AF_XDP and against the tier T1 targets. The T1 targets are defined for 16 vCPU, so a smaller guest shows its measurement next to the unscaled target. The TLS target is the proposal of Spike S2. The coordinator runs the script on the guest, because workers cannot reach it, and publishes the results in a later commit. The [README](https://github.com/alrawi/FixingPointSystem/blob/main/bench/README.md#the-qa-06-suite-qa06) lists the options and the output files.

Round 2 of QA-06 repaired the runner after the first full run (bug #746 follow up): the kernel arm server now outlives the client and its listen queue counters are recorded, a signal death of either side fails the level, both namespaces' sysctls are recorded, the ladders are finer with ladders of their own for one worker, `--repeat`, `--sustain 120`, `--preset trn31` with a dry run that prints the expected runtime, and `bench/qa06/publish.py` publishes an interim result without MAC addresses. The package stays open until a run on the guest meets the acceptance rows.

Round 4 of QA-06 (2026-11-29, after the run that decided TRN-31 under the owner's rule C) changes how a result is read. The level of a backend that the summary compares is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat; the refined rungs are repeated as often as the ladders, and the best level of any one repeat is shown as the range and is never compared. A session rate or concurrency ladder that a backend passes at its top rung is extended upward in the same run, in steps of at most 10%, until a level that no repeat passed (`--max-extensions` caps it), and a cell that is still the top of its ladder carries no ratio and no verdict. The 120 s run of each backend is at its compared session rate level and steps down the measured levels when it fails, until one holds or three more have failed, and the session rate ratio and verdict come from the levels that each backend held for 120 s. `bench/qa06/publish.py` also publishes the agent logs of the levels that a refining pass carried, the 120 s runs with their snapshot files, and joins the records of one backend from two runs of one commit. The agent log parser accepts the `stack second` line of TRN-41 and the fields that bug 772 adds to the memory guard line. The package closes on the first full run after round 4 that meets every item in one published directory.

Round 5 of QA-06 (vetting of 2026-12-13) prepares the next full run, which is the closing run of TRN-41 and the deciding run of TRN-31. At the compared session rate level each backend makes three hold runs of 120 s and one of 600 s, stops a level at its first run that is not held, and steps down the measured rungs. A run is not held when the server side completes below 90% of the offered rate in three seconds in a row of the steady phase, read from the snapshot files, or on AF_XDP when a `stack second` line counts a SYN dropped at a full backlog. The summary lists for each hold run the seconds below 90%, the longest row of them and the hub resets at a full queue, and for each level of an offered rate the share of the planned sessions that the client started, with `offer bound` below 97%. The AF_XDP session rate ladder reaches 140,000 before the extensions, `--overload-step` runs the overload step of TRN-41 as plan phases and checks every second from 15 s after the step, the runner accepts the agent flag `lane-timer-slack-ns`, and `bench/qa06/publish.py` publishes the hold runs under `hold/` and the overload step under `overload/`.

QA-14 (bug #850, from 2026-12-22) changes the concurrency benchmark. The change is in the benchmark and not in the engine, and it makes nothing in the product better.

**How a level opens.** A concurrency level opens at 100,000 sessions a second, the tier T1 figure for new sessions. Its ramp is the larger of `--ramp` (3 s) and the level divided by 100,000, rounded up to a whole second: 3 s up to 300,000 sessions, 5 s at 484,000, 10 s at 1,000,000 and 20 s at 2,000,000. Every session is held until the end of the steady phase. `--concurrency-open-rate N` sets another rate, and 0 keeps the fixed ramp of before. A run with a level at another rate is diagnostic and is never compared or published. A ramp above 28 s (a level above 2,800,000) is refused, because the agent resets the client sessions that are still open 30 s after the load phases.

**What counts as held.** A level passes when it meets the earlier bar, the server side holds at least 99.9% of the level in every snapshot of the steady phase that is read, and the client was not behind its ramp. A level is marked offer bound when, at its first snapshot of the steady phase, the client had started less than 97% of what its ramp asked one second earlier, the level times (ramp - 1) / ramp. The first lines of the steady phase are not read, because a line can be one snapshot old: the window of the lowest held count (`held_low`) starts 1.5 s after the first steady line of the client. "Seconds to held" is the time of the first line that shows the level, so it is an upper bound to the nearest snapshot. The summary shows the three figures for every concurrency level.

**Which cells compare.** Concurrency cells are measured this way from 2026-12-22. A cell above 300,000 of an earlier date (440,000 and 484,000 of 2026-12-19, 308,442 of 2026-12-14) opened faster and counted connects in flight, so it is never put in one table or one ratio with a later cell above 300,000. The 1,000,000 that AF_XDP and the 2,000,000 that the kernel backend passed on 2026-12-20 and 2026-12-21 were passes of the reading before QA-14, in which the client count reached the level, and not levels held through the steady phase. Cells up to 300,000 keep their plan. No published file changes. The concurrency ladder with one worker per vCPU now goes on from 400,000 to 800,000, 1,600,000 and 2,000,000.
