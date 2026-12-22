# Gate 3 acceptance suite

**Every report of this suite says NOT A GATE RESULT.** Gate 3 also needs the T1 tier on the reference host that the plan names. The plan names no such host yet, and QA-07 adds that stage. QA-15 added the stages here, which need no reference host. The wiki page [Gates](../../../docs/wiki/Gates.md) explains the design.

## Files

| File | Purpose |
|---|---|
| `run.sh` | Runs the stages and writes the report, or writes it again from the files of earlier runs (`--report`) |
| `multiagent.sh` | One run of `test-config.yaml` on three real agents through a real controller |
| `agent_finals.py` | Takes the final counters of each agent from its own control messages |
| `images.sh` | Converts the appliance image into the other disk formats and boots all five |
| `ui.sh` | The browser tests of the web UI, against a real controller with fake agents |
| `gate3_report.py` | Judges the files of the stages and writes `report.md` and `summary.json` |
| `prove-failure.sh` | The negative proofs on the files of a passing run |
| `test_gate3_report.py`, `test_agent_finals.py` | Unit tests, which need no root |

## Commands

```bash
make build-qa-gate3                  # fps-agent and fps-controller as the calling user
sudo make e2e-qa-gate3               # the multiagent stage and its negative proofs
make e2e-qa-gate3-ui                 # the UI stage (needs make ui-deps, Chromium, and Go)
make e2e-qa-gate3-images             # the images stage (needs Packer, QEMU, Go, and KVM)
make lint-qa-gate3 test-qa-gate3     # shellcheck, ruff, mypy, and the unit tests
sudo tests/gates/gate3/run.sh CONTROLLER AGENT OUT [QCOW2]
tests/gates/gate3/run.sh --report OUT
tests/gates/gate3/prove-failure.sh [--only STAGE] OUT
```

`run.sh` exits with 0 when every check of the selected stages passes, 1 when one fails, and 2 when the suite cannot run. A selected stage without files fails. No variable waives a check.

| Variable | Default | Meaning |
|---|---|---|
| `FPS_GATE3_STAGES` | `multiagent,images,ui` | Stages that `run.sh` runs and that the report judges. `t1` fails until QA-07 adds it |
| `FPS_GATE3_RATE` | `90` | Sessions per second of the multiagent run |
| `FPS_GATE3_STEADY_S` | `20` | Seconds of its steady phase |
| `FPS_NETNS` | `gate3` | Name prefix of the harness |
| `FPS_ACCEL` | by `/dev/kvm` | `kvm` or `tcg`, the accelerator of the images stage |
| `FPS_GATE3_PROOF_BOOT_WAIT` | `90` | `FPS_TEST_BOOT_WAIT` of the boot of the damaged disk in the proof, which takes about 8 minutes |

## Stages and checks

**multiagent.** The three namespaces of the QA-01 harness each hold one agent with the kernel backend and both sides, and the router namespace also holds the controller. One `POST /v1/runs` names the three agents. The controller splits the host pools and the rate over them, and every agent runs the sessions of its slices on the loopback of its namespace. The checks: the run completed, passed, and was not degraded; every agent attempted sessions; `sessions_attempted`, `sessions_succeeded`, `sessions_failed`, `bytes_tx`, and `bytes_rx` of the run each equal the sum of the three agents' final counters exactly (client side, as the run totals are); the capture of each agent holds 99 to 100% of the sessions of each application that the agent attempted; and no two captures share an address.

The final counters come from the agents: the stage records the plain gRPC traffic to the controller, and `agent_finals.py` decodes the last snapshot that each agent sent. The controller's own sums are therefore not compared with themselves.

Each agent runs both sides of its own slices inside its namespace. No session crosses from one agent to another, and no device under test is between them. The stage shows that one run splits over three real agents and that their counters add up. The agents of a run draw from the same random streams, so on equal shares they send equal final counters, and then the sums do not tell the sum of three agents from three times one agent. The report says so when it happens, and the captures count the sessions of each agent on their own.

**images.** `image/convert.sh` writes raw, vhdx, vhd, and ova from the qcow2 of `image/build.sh`. The checks: `SHA256SUMS` lists all four and verifies, and the all in one role boots with `image/boot-test.sh --run` from the qcow2 and from each of the four (the vmdk of the ova), each through a qcow2 overlay whose backing file is the disk in its own format, with every check of the boot test and a completed, passed run inside the VM. The report names the accelerator. No format was booted on Hyper-V, VMware, or Azure.

**ui.** `npm run e2e:controller` of UI-07 with the JSON reporter. The checks: every test that `playwright --list` names at the commit ran and passed, none was skipped, and the project was Chromium with retries 0.

## Output

| Path in OUT | Content |
|---|---|
| `report.md`, `summary.json` | Every check with its measured value. The first and last line of both say NOT A GATE RESULT |
| `multiagent/run.json`, `run-report.json`, `test-config.yaml`, `context.json` | The run |
| `multiagent/agents/*.final.json`, `multiagent/control.pcapng` | The final counters of each agent and the traffic they come from |
| `multiagent/captures/` | The capture of each agent, its realism report, and its addresses |
| `multiagent/*.log` | Logs of the controller and the agents |
| `images/SHA256SUMS`, `sha256sum.log`, `context.json`, `convert.log` | The conversion |
| `images/boot-FORMAT/` | `disk.json`, `boot-test.log`, and the files of the run in the VM |
| `images/disks/` | The disk images, which the workflow does not upload |
| `ui/list.json`, `report.json`, `context.json` | The tests that the commit has and what ran |

## Negative proofs

`prove-failure.sh` damages a copy of the files of a passing run and passes only when the gate fails with exit code 1 and names the check: the totals with the counters of one agent left out, one capture removed, one format left out, a raw disk whose first MiB is zeroed, and a UI report with one failed and with one skipped test.
