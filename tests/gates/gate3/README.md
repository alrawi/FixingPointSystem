# Gate 3 acceptance suite

**A report of this suite says NOT A GATE RESULT unless it is made as follows.** A report is a gate result only when all four stages are selected and made every check on their own files, they record one commit and where they ran, and the t1 stage ran its gate profile on the reference host that the plan names, with 16 vCPUs under KVM. A failed gate result is still a gate result. The plan names fps-qa06 since 2026-12-22 (`REFERENCE_HOST` in `gate3_report.py`). QA-15 added the stages that need no reference host, and QA-07 the t1 stage. The wiki page [Gates](../../../docs/wiki/Gates.md) explains the design.

## Files

| File | Purpose |
|---|---|
| `run.sh` | Runs the stages and writes the report, or writes it again from the files of earlier runs (`--report`) |
| `multiagent.sh` | One run of `test-config.yaml` on three real agents through a real controller |
| `agent_finals.py` | Takes the final counters of each agent from its own control messages |
| `syn_starts.py` | Writes when the capture of each agent opened its TCP connections |
| `images.sh` | Converts the appliance image into the other disk formats and boots all five |
| `ui.sh` | The browser tests of the web UI, against a real controller with fake agents |
| `t1.sh` | Stage t1: the three rows of tier T1, gate or small profile |
| `t1_run.py`, `t1_plan.py` | The driver of stage t1 (checks, steal sampling, void runs, publishing) and its planned runs |
| `t1_http.py` | One bench/qa06 run with a scenario of `modules/http1`, for a figure with no bar |
| `ran_on.py` | Where a stage runs, the `ran_on` field of its `context.json` |
| `gate3_report.py` | Judges the files of the stages and writes `report.md` and `summary.json` |
| `prove-failure.sh` | The negative proofs on the files of a passing run |
| `test_gate3_report.py`, `test_gate3_t1.py`, `test_gate3_ran_on.py`, `test_agent_finals.py` | Unit tests, which need no root |
| `fixtures/` | Start offsets of two `qa-gate3` runs for the unit tests: one of bug 875 and one after its fix |

## Commands

```bash
make build-qa-gate3                  # the shipped fps-agent (static musl, needs musl-tools) and fps-controller as the calling user
sudo make e2e-qa-gate3               # the multiagent stage and its negative proofs
make e2e-qa-gate3-ui                 # the UI stage (needs make ui-deps, Chromium, and Go)
make e2e-qa-gate3-images             # the images stage (needs Packer, QEMU, Go, and KVM)
make lint-qa-gate3 test-qa-gate3     # shellcheck, ruff, mypy, and the unit tests
sudo tests/gates/gate3/run.sh CONTROLLER AGENT OUT [QCOW2]
tests/gates/gate3/t1.sh OUT --profile gate --client-if IF --server-if IF [--agent PATH]
tests/gates/gate3/t1.sh OUT --profile small [--agent PATH]
python3 -I tests/gates/gate3/t1_run.py publish OUT DEST
tests/gates/gate3/run.sh --report OUT
tests/gates/gate3/prove-failure.sh [--only STAGE] OUT
```

`run.sh` exits with 0 when every check of the selected stages passes, 1 when one fails, and 2 when the suite cannot run. A selected stage without files fails. No variable waives a check.

| Variable | Default | Meaning |
|---|---|---|
| `FPS_GATE3_STAGES` | `multiagent,images,ui` | Stages that `run.sh` runs and that the report judges. `t1` is not a default and never runs in a workflow |
| `FPS_GATE3_T1_PROFILE`, `FPS_GATE3_T1_CLIENT_IF`, `FPS_GATE3_T1_SERVER_IF` | `gate`, none, none | Profile and ports of stage t1 under `run.sh` |
| `FPS_GATE3_RATE` | `90` | Sessions per second of the multiagent run |
| `FPS_GATE3_STEADY_S` | `20` | Seconds of its steady phase |
| `FPS_NETNS` | `gate3` | Name prefix of the harness |
| `FPS_ACCEL` | by `/dev/kvm` | `kvm` or `tcg`, the accelerator of the images stage |
| `FPS_GATE3_PROOF_BOOT_WAIT` | `90` | `FPS_TEST_BOOT_WAIT` of the boot of the damaged disk in the proof, which takes about 8 minutes |

## Joining the four stages

The workflow never runs t1, so the report of a trial or of the run of record is written from the artifacts of the workflow and the files of a t1 run on the host. Every `context.json` has a field `ran_on`: the run id, the run attempt and the runner image in a workflow, and the host name outside one. The report prints it for each stage, and is a gate result only when multiagent, images and ui name one workflow run.

1. On the host, run t1 from a clean checkout of the commit: `tests/gates/gate3/t1.sh T1 --profile gate --client-if IF --server-if IF`.
2. Copy its files without MAC addresses: `python3 -I tests/gates/gate3/t1_run.py publish T1 PUB`.
3. Download the three artifacts of the `qa-gate3` push run of the same commit into a new directory OUT, each into the directory of its stage:

```
run=$(gh run list --workflow qa-gate3.yml --event push --commit FULL_SHA --json databaseId --jq '.[0].databaseId')
for stage in multiagent images ui; do gh run download "$run" -n "gate3-$stage" -D "OUT/$stage"; done
cp -r PUB/t1 OUT/t1
FPS_GATE3_STAGES=multiagent,images,ui,t1 tests/gates/gate3/run.sh --report OUT
```

The push run exists when the commit changed a path that the workflow names. The report has to come from a checkout of the same commit, so that it judges with the rules of that commit.

## Stages and checks

**multiagent.** The three namespaces of the QA-01 harness each hold one agent with the kernel backend and both sides, and the router namespace also holds the controller. One `POST /v1/runs` names the three agents. The controller splits the host pools and the rate over them, and every agent runs the sessions of its slices on the loopback of its namespace. The checks: the run completed, passed, and was not degraded; every agent attempted sessions; `sessions_attempted`, `sessions_succeeded`, `sessions_failed`, `bytes_tx`, and `bytes_rx` of the run each equal the sum of the three agents' final counters exactly (client side, as the run totals are); the capture of each agent holds 99 to 100% of the sessions of each application that the agent attempted; no two captures share an address; no two agents are in step; and no two agents sent the same final counters.

**In step.** `multiagent.sh` takes the TCP connection requests (SYN without ACK, leaving out a request that was sent again) of each capture with `tshark`, and `syn_starts.py` writes them as seconds since the first one, with the SHA-256 of the capture. For each pair of agents, the median distance of the n-th starts of the two has to be at least the mean gap between the starts of the first agent. The report shows both numbers and their ratio. The rule holds for equal shares, which `test-config.yaml` gives: with unequal shares the n-th starts drift apart by themselves. A start file that is absent, empty, of another capture, or holds fewer than 100 starts fails the check. Three agents that drew the same streams (bug 875) had ratios of 0.05 to 0.16, and the first run after the fix had 10.1 to 21.5. The comparison is by position, the n-th start of one capture against the n-th of the other, so a capture whose positions are shifted can look out of step when it is not; the check of the final counters covers that case, because agents that drew the same streams send the same counters.

The final counters come from the agents: the stage records the plain gRPC traffic to the controller, and `agent_finals.py` decodes the last snapshot that each agent sent. The controller's own sums are therefore not compared with themselves.

Each agent runs both sides of its own slices inside its namespace. No session crosses from one agent to another, and no device under test is between them. The stage shows that one run splits over three real agents and that their counters add up.

**images.** `image/convert.sh` writes raw, vhdx, vhd, and ova from the qcow2 of `image/build.sh`. The checks: `SHA256SUMS` lists all four and verifies, and the all in one role boots with `image/boot-test.sh --run` from the qcow2 and from each of the four (the vmdk of the ova), each through a qcow2 overlay whose backing file is the disk in its own format, with every check of the boot test and a completed, passed run inside the VM. The report names the accelerator. No format was booted on Hyper-V, VMware, or Azure.

**ui.** `npm run e2e:controller` of UI-07 with the JSON reporter. The checks: every test that `playwright --list` names at the commit ran and passed, none was skipped, and the project was Chromium with retries 0.

## Stage t1

Run `t1.sh` on the host from a clean checkout, with the agent that ships built from that commit (`cargo build --release --locked --target x86_64-unknown-linux-musl -p fps-agent`, which needs `musl-gcc` and `make`). The gate profile refuses an agent of another target, and the small profile warns (AGT-33). `context.json` records `agent_target` and `agent_allocator`, and the report names both. It refuses a dirty checkout and an agent file older than the commit; `cargo` does not rebuild an agent whose sources did not change, so build into a new target directory. It needs root and calls `sudo -n` itself. The output directory must not hold an earlier t1 run. At its end it writes `OUT/t1.done` with the exit code, so it can run under `nohup`.

| Profile | Where | Runs | Expected |
|---|---|---|---|
| `gate` | two ports joined outside the host | a discarded warm up; throughput 3 times; 100,000 sessions/s held for 120, 120, 120 and 600 s; 2,000,000 sessions 3 times with 60 s steady; one HTTP/1.1 figure each for throughput and new sessions | about 30 min, and three times that when every run takes its three attempts |
| `small` | a veth pair that bench/qa06 builds and deletes | once each: 16 flows, 100 sessions/s for 10 s, 200 sessions (the two counts of sessions are at least the vCPU count) | about 3 min |

Every run is one call of bench/qa06 with `--backends af_xdp --max-extensions 0` and no other setting of the agent. The stage sets nothing on the ports, so bring them to the state of the session (link, promiscuous mode, queue count) before it.

**Warm up.** The gate profile starts with one run of the 16 flow level of the throughput row, about 30 s, because in the rehearsal and in the trial of 2026-12-22 that level of the first run was slower (9.84 and 10.13 Gbit/s against 16.6 to 16.9 later). The report lists it with its value, exit code, failed sessions and frames dropped between lanes, or says what cannot be read, and marks it discarded. No row reads it and its result, a failure included, changes no verdict. It does not run again when it is void. A gate profile without exactly one warm up run fails "Every run is accounted for", so the files of a t1 run made before the warm up do not pass with this report. The small profile has none.

**Rules.** A throughput run is one pass of the bench/qa06 ladder (16, 64 and 256 flows). Its value is the best level that passed, at least 10 Gbit/s in the gate profile, and the run fails when ANY level of its ladder has a failed session or a frame dropped between lanes, which is stricter than the row of bench/qa06. A hold run is held as round 5 of QA-06 reads it; and it also fails when it is offer bound, that is when the client started less than 97% of the planned sessions. This is stricter than round 5 of QA-06, which only marks it. A concurrency run is read as QA-14 reads a level. A signal exit, an agent flag, a memory limit, another open rate or a missing file fails the run. The small profile judges the same things at smoke levels and no throughput bar. There is no waiver.

**Steal.** `engine/fps-datapath/results/trn41/steal.sh` samples once a second. The steal of a run is taken from the last sample before its call of bench/qa06 to the first after it, so the setup of the call counts too. Above 1% the run is void and runs again, at most three attempts in all. Every attempt keeps its directory and is listed in the report. This holds for the figures as well.

**HTTP/1.1 figures.** bench/qa06 has no option for another scenario, so `t1_http.py` replaces, in its own process, the module tree, the scenario directory and the scenario of one row. Both figures use `single_fetch`: `body_size=1048576` for throughput, and `body_size=64` for new sessions (one hold run of 120 s). No scenario of the module keeps a session open for a set time, so concurrent sessions have no figure. A figure has no bar; the stage fails when it is not recorded. The HTTP/1.1 figure of throughput carries its data in one direction (a 1 MiB response to a short request), where the row adds both; on 10G ports it cannot read above about 10 Gbit/s. The documents of the figure runs are never published with `bench/qa06/publish.py`.

**Publishing.** `t1_run.py publish OUT DEST` copies a finished run for a commit: logs and snapshot lines gzipped, module copies left out, MAC addresses removed. `report.md` and `summary.json` name no MAC or IP address.

`prove-failure.sh --only t1 OUT` damages a passing run: a removed concurrency result, left out steal samples and a throughput run with an agent flag.

## Output

| Path in OUT | Content |
|---|---|
| `report.md`, `summary.json` | Every check with its measured value. The first and last line of both say NOT A GATE RESULT |
| `multiagent/run.json`, `run-report.json`, `test-config.yaml`, `context.json` | The run |
| `multiagent/agents/*.final.json`, `multiagent/control.pcapng` | The final counters of each agent and the traffic they come from |
| `multiagent/captures/` | The capture of each agent, its realism report, its addresses, and its connection starts |
| `multiagent/*.log` | Logs of the controller and the agents |
| `images/SHA256SUMS`, `sha256sum.log`, `context.json`, `convert.log` | The conversion |
| `images/boot-FORMAT/` | `disk.json`, `boot-test.log`, and the files of the run in the VM |
| `images/disks/` | The disk images, which the workflow does not upload |
| `ui/list.json`, `report.json`, `context.json` | The tests that the commit has and what ran |
| `t1/context.json`, `attempts.jsonl`, `steal.tsv` | Host, commit and agent of stage t1, every finished run, and the steal samples |
| `t1/runs/SLOT.aN/` | The output of bench/qa06 of attempt N of a run, with `runner.log` |

## Negative proofs

`prove-failure.sh` damages a copy of the files of a passing run and passes only when the gate fails with exit code 1 and names the check: the totals with the counters of one agent left out, one capture removed, the connection starts of one agent copied over another, the final counters of one agent copied over another, one format left out, a raw disk whose first MiB is zeroed, and a UI report with one failed and with one skipped test.
