# Benchmark baselines

This directory records benchmark baselines as JSON and fails a run that regresses beyond a stated tolerance. The tools need only the Python 3.10 standard library.

| Path | Purpose |
|---|---|
| `compare.py` | Compares a result file with a baseline file and exits with 1 on a regression |
| `s1_adapter.py` | Converts a Spike S1 results directory into the format below |
| `baselines/` | Reviewed baseline files, one per suite and host |
| `test_compare.py`, `test_s1_adapter.py` | Unit and component tests, which run no benchmark |
| `qa06/` | The QA-06 suite: benchmark definitions and the runner for one KVM guest, kernel backend against AF_XDP (see below) |
| `requirements.txt` | pytest, ruff, and mypy for the checks |

## Commands

```bash
make lint-qa-bench test-qa-bench        # the checks that CI runs
make bench-s1                           # a real S1 run compared with the S1 baseline
make bench-s1 BENCH_COMPARE_ARGS=--require-same-host   # what the nightly owner host job runs
python3 bench/s1_adapter.py spikes/s1-engine/results/<label> -o result.json
python3 bench/compare.py result.json bench/baselines/s1-engine-phase0-container.json
python3 bench/compare.py result.json baseline.json --json report.json --require-same-host
```

`compare.py` exits with 0 when every baseline metric holds, with 1 when a metric regressed or is missing from the result, and with 2 when an input file is invalid or the two files name different suites. `--tolerance` sets the relative tolerance for baseline metrics that state none, which is 0.10 by default. A host whose `cpu` or `vcpus` differs from the baseline host prints a note, and `--require-same-host` turns that note into a failure.

`make bench-s1` takes about three minutes. It builds the spike in release mode, runs `spikes/s1-engine/run-bench.sh` with the label in `BENCH_LABEL`, converts the results, and compares them with the baseline in `BENCH_BASELINE`. The converted result and the JSON report land in `target/bench/`. `BENCH_COMPARE_ARGS` adds flags to the comparison. `DUR` shortens each run for a smoke test, for example `DUR=3 make bench-s1`, but such a run says nothing about performance.

## Registering the owner host

Decision D12 item 6 makes the owner's Linux server the benchmark host. A GitHub Actions self hosted runner on that server runs the `nightly` job of `.github/workflows/qa-bench.yml` at 02:17 UTC every night and on request through the Actions tab. The owner does the registration, because it needs admin rights on the repository and on the server. No agent holds the registration token.

### Security caveat

A self hosted runner executes the job's code on the owner's machine with the rights of the runner user. The repository is public, so anyone can open a pull request from a fork. We therefore never run pull request jobs, fork or not, on this runner. The `nightly` job runs only for the events `schedule` and `workflow_dispatch` on `main`, and it carries the guard `github.repository == 'alrawi/FixingPointSystem'`. Keep these rules when you change the workflow.

- Do not add `pull_request`, `pull_request_target`, or `issue_comment` triggers to a job that uses `fps-bench`.
- Under Settings, Actions, General, set "Fork pull request workflows from outside collaborators" to "Require approval for all outside collaborators".
- Run the service as a dedicated user without sudo, without SSH keys, and without access to other projects. Keep secrets out of the job, which needs none.
- Give the runner only the label set below, so no other job selects it by accident.

### What the host needs

| Need | Detail |
|---|---|
| OS | Linux on x86_64 or aarch64 with glibc and systemd, and outbound HTTPS to github.com and the Actions endpoints |
| Rust | A stable toolchain from rustup for the runner user, with `cargo` and `rustc` on its `PATH`, and a C linker (`build-essential`) |
| Python | Python 3.10 or newer as `python3`, with only the standard library needed for the benchmark |
| Tools | `git`, `make`, `curl`, and `tar` |
| Quiet | Nothing else heavy during 00:50 to 03:30 UTC, because the run takes about three minutes and tolerates 10% noise, and a host test of up to an hour that starts before 00:50 ends before the run |
| Stable | The same CPU model and vCPU count as when the baseline was recorded, which `--require-same-host` enforces, and a fixed CPU governor such as `performance` |
| Limits | A hard limit of 65536 open files or more, because the script raises the soft limit to the hard limit for 4000 connections |
| Conntrack | No connection tracking on loopback when the `nf_conntrack` module is loaded, for example by Tailscale, Docker, or a firewall. The suite opens about 50,000 loopback connections a second, and conntrack keeps each closed one for 120 seconds, so the table fills and the kernel logs `nf_conntrack: table full, dropping packet`. Every scenario after the first then fails with `connect_timedout`. See [Tuning the host](#tuning-the-host) |

### Install and register the runner

1. Create the runner user, for example `sudo useradd --create-home --shell /bin/bash fps-runner`, and install rustup as that user.
2. In the repository open Settings, Actions, Runners, New self-hosted runner, and pick Linux with the architecture of the server. GitHub shows the download commands and a registration token that expires after one hour.
3. As `fps-runner`, run the download and extract commands from that page into `~/actions-runner`.
4. Register with the exact label.

   ```bash
   cd ~/actions-runner
   ./config.sh --url https://github.com/alrawi/FixingPointSystem --token <TOKEN> \
     --name owner-host --labels fps-bench --unattended
   ```

   The runner adds the labels `self-hosted`, `linux`, and the architecture on its own, so the job's `runs-on: [self-hosted, linux, fps-bench]` matches only this runner. Do not add the label `fps-bench` to any other machine, because the baseline belongs to one host.
5. Install it as a service that survives reboots, and start it, as root from the runner directory.

   ```bash
   sudo ./svc.sh install fps-runner
   sudo ./svc.sh start
   sudo ./svc.sh status
   ```

   The runner then appears as Idle under Settings, Actions, Runners.
6. Check the setup once. Run the workflow `qa-bench` from the Actions tab (Run workflow on `main`). Without a baseline the first run records a candidate and ends with a warning.

### Record the baseline of the host

The comparison needs a baseline recorded on this same host. The S1 baseline of the container cannot replace it, because `--require-same-host` fails when the CPU or the vCPU count differs.

1. Download the artifact `s1-nightly-<run id>` of the first run. It holds `target/bench/s1-engine.json` and the raw results with `host.txt`.
2. Open a pull request that follows the six steps of [Refreshing a baseline](#refreshing-a-baseline). It commits the raw files as `spikes/s1-engine/results/owner-host-nightly/` and the adapter output as `bench/baselines/s1-engine-owner-host.json`, and it adds a row to the baseline table. Name the host in the description.
3. From the next night the job runs `make bench-s1 BENCH_COMPARE_ARGS=--require-same-host` against that file and uploads `target/bench/` with the text log, the converted result, and `s1-engine-report.json`. A regression fails the job and the run summary shows the table.

To use another baseline file for a manual run, enter its file name under `bench/baselines/` in the Run workflow form.

### Tuning the host

Two settings keep the numbers clean, and a oneshot systemd unit applies both at every boot.

1. Exempt loopback from connection tracking in a table of its own, so rules that other software manages stay untouched. Put this in `/etc/fps-bench-tune.nft`:

   ```
   table inet fps_notrack
   delete table inet fps_notrack
   table inet fps_notrack {
     chain prerouting { type filter hook prerouting priority raw; policy accept; iif "lo" notrack }
     chain output { type filter hook output priority raw; policy accept; oif "lo" notrack }
   }
   ```

2. Set the CPU governor to `performance` on every CPU.

3. A unit `fps-bench-tune.service` with `Type=oneshot`, `RemainAfterExit=yes`, and `WantedBy=multi-user.target` runs `nft -f /etc/fps-bench-tune.nft` and writes `performance` to every `scaling_governor`. Check with `sudo nft list table inet fps_notrack` and `cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor`.

Never enable a stock `nftables.service` for this, because its default configuration starts with `flush ruleset` and would remove the rules of Tailscale or Docker.

## The fps-bench/v1 format

Result files and baseline files share one format. Unknown top level keys are ignored, so a file may carry notes.

```json
{
  "format": "fps-bench/v1",
  "suite": "s1-engine",
  "recorded": "2026-11-02T04:02:22Z",
  "source": "spikes/s1-engine/results/phase0-container",
  "host": {"cpu": "Intel(R) Xeon(R) Processor @ 2.10GHz", "vcpus": 2, "kernel": "6.18.44-fc-v185"},
  "metrics": {
    "cps-interp.sessions_per_s": {"value": 27693.25, "better": "higher", "tolerance": 0.10, "unit": "sessions/s"},
    "cps-interp.latency_p99_us": {"value": 4099, "better": "lower", "tolerance": 0.25, "unit": "us"},
    "cps-interp.sessions_failed": {"value": 0, "better": "lower", "tolerance": 0, "unit": "sessions"}
  }
}
```

| Key | Required | Meaning |
|---|---|---|
| `format` | yes | Always `fps-bench/v1` |
| `suite` | yes | The benchmark suite; a result and its baseline must name the same suite |
| `host` | no | Free form host facts; `cpu` and `vcpus` take part in the host check |
| `recorded`, `source` | no | When and from which raw files the document was made |
| `metrics` | yes | A non empty map from metric name to an entry or to a bare number |
| `metrics.*.value` | yes | A finite number |
| `metrics.*.better` | no | `higher` or `lower`, default `higher` |
| `metrics.*.tolerance` | no | Allowed worsening as a fraction of the baseline value, default 0.10 |
| `metrics.*.abs_tolerance` | no | Allowed worsening in the metric's unit, default 0 |
| `metrics.*.unit` | no | A label for reports |

The baseline owns the policy. The comparison takes `better`, `tolerance`, and `abs_tolerance` from the baseline and only `value` from the result, so a result cannot loosen its own limits. A metric regresses when it is worse than the baseline value by more than `max(tolerance * abs(baseline), abs_tolerance)`. With a 10% tolerance a session rate that drops by 15% fails and one that drops by 5% passes. `abs_tolerance` exists for metrics whose baseline is zero, such as failed sessions, where any relative tolerance allows nothing. Metrics of the result that the baseline lacks are listed as extra and do not fail the run.

## The S1 adapter

`s1_adapter.py` reads `host.txt` and every `*.json` run file of one `spikes/s1-engine/results/<label>/` directory. For each run it emits five metrics.

| Metric | Direction | Tolerance |
|---|---|---|
| `<run>.sessions_per_s` | higher | 10% |
| `<run>.l7_bits_per_s` | higher | 10% |
| `<run>.latency_p50_us` | lower | 15% |
| `<run>.latency_p99_us` | lower | 25% |
| `<run>.sessions_failed` | lower | none, so one failure regresses |

Run files named `<run>-r<N>` are repetitions, and the adapter reports their mean under `<run>`. For each workload with both a `<workload>-interp` and a `<workload>-baseline` run, it adds `<workload>.interp_over_baseline`, the ratio of the two session rates with a 10% tolerance. That ratio depends less on the host than the absolute rates, so it is the metric to watch when hosts differ. The two phase 0 repetitions varied by about 2% in session rate and about 5% in p99 latency, which set the tolerances above.

## Recorded baselines

| File | Suite | Host | Source |
|---|---|---|---|
| `baselines/s1-engine-phase0-container.json` | `s1-engine` | 2 vCPU Firecracker microVM, Intel Xeon at 2.10 GHz, Linux 6.18.44 | `spikes/s1-engine/results/phase0-container/` of 2026-11-02 |
| `baselines/s1-engine-owner-host.json` | `s1-engine` | Owner host `owner-host`, 8 vCPU Intel Core i7-8705G at 3.10 GHz, Linux 7.0.0-42, rustc 1.99.1, `performance` governor, loopback not tracked | `spikes/s1-engine/results/owner-host-nightly/` of run 42231498234 on 2026-11-06 |
| `baselines/fps-interp-bulk-container.json` | `fps-interp-bulk` | 2 vCPU Firecracker microVM, Intel Xeon at 2.30 GHz, Linux 6.18.44 | `FPS_BENCH_OUT=<file> cargo bench -p fps-interp --bench bulk` of 2026-11-03 |

A test checks that the S1 baseline equals the adapter output of its committed raw files, so a hand edit of a number fails CI.

## Refreshing a baseline

A baseline changes only in a reviewed pull request that names the host and explains the change. We refresh a baseline in six steps.

1. Run the suite on the host of the baseline, or on the new fixed host, with nothing else running. For S1 that is `LABEL=<label> spikes/s1-engine/run-bench.sh`.
2. Compare the new run with the current baseline with `bench/compare.py`, and keep the report for the pull request.
3. Commit the raw results directory, including `host.txt`, so the baseline stays reproducible.
4. Regenerate the baseline with the adapter, for example `python3 bench/s1_adapter.py spikes/s1-engine/results/<label> -o bench/baselines/s1-engine-<label>.json`. Never edit numbers by hand. A tolerance change goes into the adapter, where reviewers see it.
5. When the host changes, add a new baseline file and a row in the table above instead of overwriting the old one, and point `BENCH_BASELINE` and any CI job at the new file.
6. Open the pull request with the host details, the compare report, and the reason for the change, for example a merged optimization, a new host, or an accepted regression with its follow up issue. The reviewer checks that the raw files, the adapter output, and the baseline agree, which `make test-qa-bench` confirms.

A new suite adds its own adapter next to `s1_adapter.py`, with tests, and records its first baseline the same way.

## The QA-06 suite (`qa06/`)

`bench/qa06/run.sh OUTDIR` measures one KVM guest with the kernel backend and then the AF_XDP backend, each forced in the plan of `fps-agent run`, and compares them with each other and with tier T1. It needs the agent that ships, built in the checkout with `cargo build --release --locked --target x86_64-unknown-linux-musl -p fps-agent` (AGT-33; `--agent` names another one, and the runner warns for another target), root (it calls `sudo -n` itself), `ip`, `ethtool`, and `ss`.

```bash
sudo -n bench/qa06/run.sh /tmp/qa06-out                  # one ladder per benchmark, about 25 minutes on 8 vCPU
bench/qa06/run.sh /tmp/qa06-plan --preset trn31 --dry-run  # the plan list and the expected runtime, no root
sudo -n bench/qa06/run.sh /tmp/qa06-out --preset trn31   # the QA-06 acceptance set, about 1 h 55 min on 8 vCPU plus extensions
python3 bench/qa06/publish.py /tmp/qa06-out bench/qa06/results/<label>   # interim result, MACs removed
bench/qa06/run.sh /tmp/qa06-dry --dry-run --smoke        # plans and commands only, no root
sudo -n bench/qa06/run.sh /tmp/qa06-smoke --smoke --steady 4 --ramp 2 --workers 2   # veth pair in a sandbox, not a result
python3 bench/compare.py /tmp/qa06-out/af_xdp.json /tmp/qa06-out/kernel.json
```

| Benchmark | Scenario | Load | Measure | T1 target (16 vCPU) |
|---|---|---|---|---|
| `throughput` | 1 MiB each way per TCP session | closed loop: 16, 64, 256 flows (one worker: 4, 16, 64) | payload Gbit/s, both directions | 10 Gbit/s |
| `session_rate` | 64 bytes each way, then close | open loop: 50,000 to 100,000 per second in steps of 10,000 (one worker: 5,000 to 25,000) | sessions that complete per second | 100,000 per second |
| `concurrency` | 16 bytes, hold for the whole run, 16 bytes | closed loop: 20,000, 50,000, 100,000, 200,000, 400,000, 800,000, 1,600,000, 2,000,000 sessions (one worker: 2,500 to 40,000) | peak open sessions | 2,000,000 |
| `tls` | full TLS 1.3 handshake (chrome-136, server-tls13), 64 bytes | open loop: 2,500, 10,000, 19,000 per second (one worker: 1,000 to 3,000) | handshakes per second | 19,000 per second, a proposal of Spike S2 |

Added by QA-14 (bug #850): `--concurrency-open-rate N` (default 100,000; 0 for the fixed ramp of `--ramp`). A concurrency level ramps for the level over N seconds, at least `--ramp`. It passes only when the server side holds 99.9% of it through the steady phase after its first 2 s, and it is offer bound when the client had started less than 97% of what its ramp asked one second before the first steady snapshot. See the Benchmarks page.

Options added in round 2: `--one-worker` runs the ladders with one worker on levels of their own (`--one-worker-levels BENCH=a,b,c` replaces them); `--repeat N` runs each ladder of the full worker series N times and the summary shows the range (`--repeat-only BENCH,BENCH` limits it); `--sustain 120` runs `session_rate` once per backend at its best sustained level with 120 s of steady load (`--sustain-level` names the level when the run has no session rate ladder; `--steady` keeps its meaning, the steady seconds of every level); `--memory-limit auto|off|SIZE` is passed to the agent and the `memory guard:` line of each level is recorded; `--server-linger` defaults to 0, which derives 40 s from the client's longest run. `--preset trn31` sets both backends, `--one-worker`, `--repeat 3 --repeat-only session_rate,concurrency` and `--sustain 120`, and `--dry-run` prints the plan list and the expected runtime of any option set. The kernel arm starts the server first, gives it a linger that outlives the client (the client ends at most 30 s after its phases), reads `ListenOverflows` and `ListenDrops` of the server namespace before and after each level, and records the server's exit code and log. Any exit code outside 0 and 1 from either side (a signal death) fails the level and both codes are kept. Both namespaces' sysctls are recorded. The summary prints the receive queue count of each port from the agent's `bound port` line, the handoff and kernel receive counters of the lanes, the memory guard lines, and lists every level that may have failed for a reason of the setup. `publish.py OUTDIR... DEST` copies the result files and the agent logs, removes every MAC address, and writes a README that says INTERIM. It commits nothing.

Added in round 3 (bug 754 guard, bug 759): the runner marks a level `memory_bound` when the end of run `memory guard:` line of any process says `refused N (` with N above 0 (N counts sides that the guard refused or never started, and since bug #780 the starts that the open loop cap held back, the last field inside the parentheses, `held back by the open loop cap h`; the start line, the cause line and the plan warning never match). A memory bound level never passes, so it is never sustained, and its cell in the summary reads `(memory bound)`. Each record keeps the guard lines of each process (`memory_guard_by_side`) and `memory`: the memory per held session side, which is the available memory at the start, less the least available, over the peak live sides (the kernel arm takes the largest start, the smallest least and the sum of the peaks of its two processes). The summary lists it for every session_rate and concurrency level, and states the memory that 2,000,000 held sessions (4,000,000 sides) need at the measured cost per side, taken from the concurrency level with the most live sides, with the available memory that the guard needs to admit them (its budget is 7/8 of the available memory less 256 MiB for a process with both sides, and half of 3/4 for each process of the kernel arm since bug #772). `--refine PREV_OUTDIR` is the second step of the run that TRN-31 is decided on: for each backend it reads `PREV_OUTDIR/<backend>.json`, finds the best sustained level and the first failed level above it of session_rate and concurrency (`--refine-benchmarks` changes the list), and runs extra rungs between them in equal ratio steps until adjacent rungs are at most 10% apart (series `refine`, one run per rung, with the full number of workers). The new OUTDIR keeps the records of both passes; the refined rungs decide the sustained level, the failed level and the gap in the summary and stay out of the repeat range. With `--sustain` the 120 s steady run takes the refined best level, and the steady record of the first pass is dropped. `--dry-run` lists the bounding levels, the rungs with their steps and the expected runtime. `--agent-flag NAME=VALUE` (repeatable, AGT-32, with `--backends af_xdp` only) passes `--NAME VALUE` to every agent process, for the measurement settings `lane-spin-passes`, `lane-idle-sleep-us`, `tcp-backlog`, `tcp-rto-ms` and `lanes`. Such a run is diagnostic: its documents carry `diagnostic: true` and `options.agent_flags`, the summary starts with `DIAGNOSTIC RUN, NOT A RESULT` and compares no level, `publish.py` refuses it, and `--refine` refuses a previous OUTDIR with other flags. The two steps of the deciding run are `bench/qa06/run.sh OUT1 --preset trn31 --sustain 0` and `bench/qa06/run.sh OUT2 --preset trn31 --refine OUT1`.

Added in round 4 (the acceptance items of 2026-11-29, after the run that decided TRN-31 under rule C):

- **The compared level.** For each backend and ladder it is the highest level that passed in every repeat, with no signal exit and no memory bound mark at it in any repeat (`best_levels`, `sustained_level`). A level that passed in some repeats is context. The best level of any one repeat is the range of the summary, shown and never compared. The refined rungs are repeated as often as the ladders (`--refine` runs each rung `--repeat` times, series `refine`), and a rung that ran fewer repeats than its ladder is not passed in every repeat. Throughput keeps the passed level with the most Gbit/s, because more flows is not a harder level.
- **Extended ladders.** A session_rate or concurrency ladder (the full series and the rows with one worker) that a backend passes with a compared level and no level above it that no repeat passed is extended upward in the same run, one level at a time, in steps of at most 10% above the highest level tried (`qa06_refine.next_rung`, rounded down), each level as often as the ladder, until a level that no repeat passed. `--max-extensions N` (default 8, 0 turns it off) caps the levels per ladder and backend. A cell that is still the top of its ladder after that is marked `(top of ladder)` in the summary and has no ratio and no verdict. The extension records carry `extended: true`. A refining pass extends nothing (its first pass did).
- **The 120 s run** is at the compared session rate level of the backend. When it fails, the runner steps down to the highest measured level below it that passed in every repeat of the ladder, until one holds for 120 s or three more levels have failed. The records are series `steady`, with `steady_attempt`. The summary shows the level that each backend held for 120 s (`held_120s` in `summary.json`), and the session rate ratio and verdict come from the achieved rates of those levels. A backend with no level held for 120 s has no verdict. A refining pass with no rung still runs it.
- **`publish.py`** also publishes the agent logs of the levels that a refining pass carried from its first pass (found through `carried_from`, or in any given OUTDIR; a log that is not found is named in the README), the 120 s runs under `steady120/<backend>/` (plan, agent log, snapshot lines gzipped), and joins the records of one backend from two OUTDIRs of the same commit and guest into one document (a level in both is kept once when one is a carried copy, and refused when they differ). `--killed-bug N` names the bug at every level whose process died from a signal.
- **The agent log.** `qa06_parse` reads `fps-agent: stack second ...` lines (TRN-41; counted, the last one kept as `stack_last`) and each figure of the memory guard end line on its own, so fields that a later agent adds (bug 772) or extra lines change nothing.

Added in round 5 (vetting of 2026-12-13, before the closing run of TRN-41 and the deciding run of TRN-31):

- **Hold runs.** `--sustain` takes a comma list of steady seconds, one hold run each, at the compared session rate level of each backend; `--preset trn31` sets `120,120,120,600`, and a single number is one run as before. A level stops at its first run that is not held, and the runner steps down the measured rungs as round 4 does (up to three more levels). The records are series `steady` with `steady_attempt`, `hold_run`, `hold_runs` and `hold_seconds`, and the files are `session_rate-L.steady120`, `.steady120.h2`, `.steady120.h3` and `.steady600.h4`. A level is held when every one of its hold runs passed; `held_120s` in `summary.json` keeps its name and holds that level, and the session rate ratio and verdict come from the rate over all its steady seconds.
- **Not held.** A hold run is not held (`overload_event` says why) when the server side completed below 90% of the offered rate in three seconds in a row of the steady phase, or on AF_XDP when a `stack second` line counts a SYN dropped at a full backlog (`syn_dropped_backlog` above 0, a total since the start). The seconds are the pairs of snapshot lines in a row of the server side (`sessions.succeeded`, side `server`; the server process of the kernel arm has a file of its own) that lie in the steady phase of the client side, so the kernel server, which starts first and labels its snapshots by its own clock, is read over the seconds of the client's load. A run with no such second is not held. Every rate level records `server_seconds` (seconds read, seconds below 90%, the longest row) and `stack_totals` (`syn_dropped_backlog`, `hub_reset_queue_full`, the largest value over the lines).
- **The summary** lists for every hold run the seconds below 90%, the longest row of them, the resets of the hub at a full queue, the SYNs dropped at a full backlog, the sessions that the lanes handed to the queue of a call and the offers that found it full (`accept_handed` and `accept_full` of the stack second line, totals; `n/a` for an agent from before TRN-46), and whether it held. For every level of an offered rate (session_rate and tls) it shows the share of the planned sessions that the client started (`sessions.attempted` of the client over the integral of the offered rate over the plan phases) and marks a level below 97% `offer bound`. The mark changes no verdict.
- **AF_XDP ladder.** The session rate ladder of the AF_XDP arm has rungs up to 140,000 (10,000 apart from 50,000) before the extensions; the kernel arm keeps 50,000 to 100,000.
- **Overload step.** `--overload-step` runs, per backend after the hold runs, one run with the overload step of TRN-41 at the held level (`--overload-level L` names it, and with no hold run `--sustain-level`). The plan phases are the ramp, the level for 30 s (`steady`), 1.25 times it for 2 s (`step`), the level for 60 s (`recovery`) and the drain. `--overload-factor`, `--overload-seconds` and `--overload-after` change the factor and the two lengths (AGT-33), and the summary names the values used. The run returns, and passes, when every second from 15 s after the end of the step (the first `recovery` snapshot) to the last `recovery` snapshot completes at least 90% of the level on the server side, no guard refused a session, and no process ended outside 0 and 1 (`overload_step` in the record, `overload` in the summary). `--benchmarks none` runs no ladder, so `--backends af_xdp --benchmarks none --sustain 1800 --sustain-level L --overload-step` is the run of 1,800 s and the run with the overload step at the held level L.
- **Agent flag.** `--agent-flag lane-timer-slack-ns=N` is accepted (TRN-41 step 4). Like every agent flag it makes the run diagnostic.
- **`publish.py`** publishes the hold runs under `hold/<backend>/` and the runs with the overload step under `overload/<backend>/` (plan, agent log, snapshot lines gzipped), and the README names the offer bound levels and an overload step that did not return. The result directories of 2026-11-29 keep their `steady120/` folders.


The guest has two ports, `eth1` for the client arm and `eth2` for the server arm, joined by an isolated L2 bridge. AF_XDP runs one agent with both sides in the namespace of the ports. A kernel socket to an address of its own host uses the loopback, so the kernel arm moves `eth1` into the namespace `fpsq6c` and `eth2` into `fpsq6s` for the run, runs a server agent in one and a client agent in the other, and moves the ports back afterwards. The kernel arm also raises `net.ipv4.neigh.default.gc_thresh1..3` in the guest's initial namespace (a namespace has no such sysctl) and restores them. Nothing else on the host changes. If a run dies hard, move the ports back with `ip -n fpsq6c link set dev eth1 netns 1`, the same for `fpsq6s` and `eth2`, and delete both namespaces. The runner refuses to start while an XDP program sits on a port, unless `--detach-xdp` removes it.

Options: `--steady`, `--ramp`, `--drain` (seconds, default 10, 3, 2), `--levels BENCH=a,b,c`, `--workers N` (default one per vCPU), `--benchmarks`, `--backends`, `--agent PATH`, `--client-if`, `--server-if`.

Output: `kernel.json` and `af_xdp.json` in the format `fps-bench/v1` (suite `qa06-kvm`, metrics `<benchmark>.sustained` and `<benchmark>.peak`, host details, port facts, the XDP mode that the agent reported for each bound port, and every level with the load average, CPU busy and steal percentages), `summary.md` and `summary.json`, and a directory per backend with the plans, logs, and snapshot lines. A level is sustained when at most 0.1% of its sessions failed and its steady phase (the snapshots labelled steady, no ramp and no drain) reached 90% of its offered load (throughput: no failures). The summary lists failed sessions by reason, says plainly when a level failed by `connect_timeout`, and shows the per lane counters that the agent prints. The T1 targets are the 16 vCPU figures of the specification, and the summary says when the guest has fewer vCPUs, without scaling them. `python3 -m pytest bench/qa06` runs the tests, and `FPS_QA06_AGENT=<binary>` adds the veth smoke test as root.
