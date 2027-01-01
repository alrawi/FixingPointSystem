# Operations

This page describes the repository automation that the OPS workstream runs on GitHub, beyond the build and test workflows. It grows with each OPS package. The [Swarm Protocol](Swarm-Protocol.md) describes the scanner, and [Project Board Setup](Project-Board-Setup.md) describes the board itself.

## Project board status sync

The workflow `.github/workflows/project-sync.yml` copies the status label of each work item into the Status field of the owner's user project, so the Board views that group by Status follow the labels. It calls `tools/swarm/project_sync.py`, which needs only the Python standard library and talks to the GraphQL API.

| Trigger | What the job syncs |
|---|---|
| An issue is opened, reopened, labeled, or unlabeled | The one issue of the event, read fresh from the API |
| The schedule at minutes 7 and 37 of every hour | Every open and closed issue, which covers the relabels of the [scanner](Swarm-Protocol.md#the-scanner) a few minutes after each scanner run |
| A manual run of **Run workflow** | Every issue, and with `dry_run` set, which is the default, the job prints the planned changes and changes nothing |

The scanner relabels with the repository token, and GitHub starts no workflow for events from that token. The schedule therefore moves a card that the scanner relabeled within about 7 minutes, while a label change made by a person or an agent with its own token moves the card within one minute.

For each issue with exactly one status label, the script looks up the Status option with the same name and changes the item only when its current option differs. It adds an issue that is not yet on the board, so the sync works even before **Auto-add to project** catches the issue. The script maps the labels as follows.

| Label | Status option |
|---|---|
| `status:backlog` | Backlog |
| `status:ready` | Ready |
| `status:in-progress` | In progress |
| `status:blocked` | Blocked |
| `status:stale` | Stale |
| `status:review` | Review |
| `status:done` | Done |

The script exits with 0 when the sync succeeds and also when the secret `FPS_PROJECT_TOKEN` is absent, in which case it prints a notice and makes no request. It exits with 1 when an issue carries more than one status label or the board lacks the matching option, after it has synced every other issue. It exits with 2 when it finds no project, more than one candidate project, no Status field, or a token without the needed access.

### Owner setup

The owner completes four steps once, after the board exists as [Project Board Setup](Project-Board-Setup.md) describes.

1. Create a fine grained personal access token at https://github.com/settings/personal-access-tokens/new with the resource owner `alrawi`. Under **Repository access**, select only `alrawi/FixingPointSystem` and grant **Issues** read only access. Under **Account permissions**, grant **Projects** read and write access. A classic token with the scopes `project` and `repo` also works.
2. Store the token as the repository secret `FPS_PROJECT_TOKEN` under **Settings**, **Secrets and variables**, **Actions**.
3. Optionally store the project number as the repository variable `FPS_PROJECT_NUMBER` on the **Variables** tab of the same page. The number is the last part of the project URL, for example `1` in `https://github.com/users/alrawi/projects/1`. Without the variable the script uses the one project of `alrawi` that is linked to the repository, and it stops with an error when it finds more than one.
4. Open **Actions**, select **project-sync**, and select **Run workflow** with `dry_run` set. The log names the project and lists each planned change. Run it again with `dry_run` cleared to apply the changes, then relabel a test issue and check that its card moves within one minute.

### Running it by hand

An agent or the owner can run the same command locally with a token, for example to check one issue.

```bash
export FPS_PROJECT_TOKEN=...            # never commit or paste the token
python3 tools/swarm/project_sync.py --issue 13 --dry-run
python3 tools/swarm/project_sync.py     # sync every issue
```

Agents in sandboxed sessions cannot reach the GraphQL API, so they never run it. The tests in `tools/swarm/test_project_sync.py` replay GraphQL responses from `tools/swarm/testdata/project_sync/` and never reach the network.

## Swarm helper: blocked items

`fps_swarm.py takeover N` accepts an open item that carries `status:blocked`, `status:ready`, `status:stale`, or `status:in-progress`, as the [Swarm Protocol](Swarm-Protocol.md#takeover) says, so the coordinator no longer relabels a blocked item by hand. The takeover still checks the dependencies and the holder rule, still refuses an item without an earlier card, and still refuses an item that carries `needs:split` or `type:followup`. It does not check whether the blocking issues are closed: the new holder reads the blocking comment and decides. The label change on a win replaces `status:blocked` with `status:in-progress`.

The promotion sweep unblocks an item only when its newest `fps:block` comment names blocking issues and all of them closed as completed. For a blocked item that has no `fps:block` comment, or whose comment names no issue, the sweep now writes one line that starts with `blocked:` to stderr and leaves the labels alone. The line names the issue and says that the owner relabels it or an agent takes it over. Standard output still carries only the planned label changes, so the scanner workflow output keeps its format.

## Owner host

The owner's Linux server fat-nuc runs two kinds of work.

**Benchmark runner.** The nightly benchmark of QA-08 runs on a self hosted runner on fat-nuc with the label `fps-bench`. The owner registers it with the steps in [`bench/README.md`, section Registering the owner host](https://github.com/alrawi/FixingPointSystem/blob/main/bench/README.md#registering-the-owner-host), and [Benchmarks](Benchmarks.md) explains the comparison. The repository is public, so we keep five rules for every workflow:

1. A job that names a self hosted label runs only on `workflow_dispatch` or `schedule` on `main`, and its workflow has no pull request, push, comment, `workflow_run`, or `workflow_call` trigger.
2. The job holds `contents: read`, no secret, `persist-credentials: false`, and `timeout-minutes`.
3. Inputs are choices that reach scripts through `env`.
4. No step uses sudo or changes the network, firewall, kernel, services, or packages of the host.
5. Only the owner changes the host, the runner, or these rules.

**Host tests.** Since decision [D13](https://github.com/alrawi/FixingPointSystem/blob/main/docs/decisions/0013-autonomous-coordination.md), tests that need a real host run on fat-nuc through the owner's relay, never through a workflow:

- The coordinator writes a job file that names a commit on GitHub and a command, into a bridge folder on the owner's laptop. A Claude Code session there runs the job on fat-nuc over SSH, in a clone at `~/fps-hosttest/repo` that is separate from the runner.
- The relay rejects a job whose command reaches the runner, Tailscale, nftables, systemd, packages, or the network outside the repository.
- The relay takes a snapshot of the protected services before and after each job, deletes the network namespaces the job created, and stops all jobs if anything else changed.
- The coordinator sends only commits that passed CI and the Jev gate, never sends a job between 00:50 and 03:30 UTC, and never sends a secret.
- Logs that come back are redacted, and a host test result in a pull request quotes only the outcome and the measured values, never an address of the host.

**KVM guest for QA-06.** On 2026-11-28 the owner gave a second server, rtx4k-01, for the KVM measurements, and the coordinator may use it. It also runs the owner's other workloads.

- The guest `fps-qa06` was built by the owner's relay with the script in the relay's task folder: 8 vCPUs, and two virtio_net data ports joined by an isolated bridge on the host.
- The coordinator reaches the guest over SSH with a key of its own, which never enters the repository, and runs QA-06, TRN-19, TRN-38 and AGT-31 host tests inside it.
- Inside the guest the coordinator may use sudo, build, and attach XDP programs on `eth1` and `eth2`. It changes nothing on the host itself: no packages, firewall, bridge, libvirt or vhost settings. Those changes go to the owner's relay as a one-off task that the owner starts.
- Results record the CPU steal of the guest, because another workload shares the host without a cpuset.
- A result in a pull request names the host and guest, never an address.

### Self hosted runner check

`tools/swarm/check_self_hosted.py` reads every file of `.github/workflows/` and enforces rules 1 and 2 above, so a workflow that names a self hosted runner cannot reach `main` with a trigger that an outsider or an unreviewed branch can pull. A job is self hosted unless every `runs-on` label is `ubuntu-*`, `windows-*`, or `macos-*`. The label `self-hosted`, the label `fps-bench`, any other name, a runner group, and an expression that the check cannot resolve all count as self hosted, so a typo fails closed. The check fails a self hosted job unless all of these hold.

| Rule | What the check reads |
|---|---|
| Triggers | The workflow starts only on `workflow_dispatch` and `schedule`. Any other event fails, among them `push`, `pull_request`, `pull_request_target`, `issue_comment`, `workflow_run`, and `workflow_call`, in the mapping, list, or single name form of `on:` |
| Permissions | The job, or else the workflow, has `permissions` with `contents: read` and no `write` value |
| Checkout | The job has an `actions/checkout` step, and every such step sets `persist-credentials: false` |
| Timeout | The job sets `timeout-minutes` to a positive whole number |

The check does not accept a job level `if:` in place of the trigger rule. A guard such as `github.event_name == 'schedule'` sits in the same file as the triggers, and one wrong clause sends code of a fork to the owner host, while the trigger list is a plain set that the check reads exactly. A workflow that has a self hosted job and a `push` or `pull_request` trigger therefore fails whatever its `if:` says, and the job moves to a workflow of its own. Keep the `if:` as a second layer: `workflow_dispatch` starts the file on any branch, and only `github.ref == 'refs/heads/main'` keeps that run off the host. The check cannot prove an expression, so it only warns on stderr when a self hosted job has no `if:` that names that condition, and the warning does not change the exit code.

The command exits with 0 when every workflow passes, with 1 when a rule fails, and with 2 when a workflow file cannot be parsed. It does not check the parts of the rules that need a reading of the steps, which are the ban on a secret in rule 2 and rules 3 to 5 on inputs, sudo, and host changes, so a reviewer still reads those. Run it with `python3 -I tools/swarm/check_self_hosted.py`. Its tests in `tools/swarm/test_check_self_hosted.py` build workflows in a temporary directory, and they also load the real workflows, so a new workflow with a self hosted label and a wrong trigger fails the tests as well as the step.

On `main` the check reports one workflow today: `qa-bench.yml` holds the self hosted `nightly` job and also starts on `push` and `pull_request`. Its job guard keeps that job to `schedule` and to `workflow_dispatch` on `main`, but the rule wants the nightly job in a workflow of its own. The owner asked on 2026-11-10 that `qa-bench.yml` stay untouched, so the split waits for the owner, and until then CI runs the check's tests but does not run the check on `main`.

## Release workflow

The workflow `.github/workflows/release.yml` builds the versioned artifacts of a release, writes `SHA256SUMS`, takes the release notes from `docs/release/`, and creates a draft of the GitHub release. The owner publishes the draft. Only the coordinator edits this file, as with every workflow.

| Trigger | Result |
|---|---|
| A push of a tag `v*` | A draft of a release. The tag must look like `v1.2.3` or `v1.2.3-rc.1`, and a tag with a suffix becomes a pre-release |
| A manual run of **Run workflow** with `dry_run` set, which is the default | The same build on the chosen branch or tag. It keeps everything as the workflow artifact `release-<version>` and creates no release. A branch run is versioned `0.0.0-dryrun.<short sha>`, or with `dry_version` as that version, for a trial of an update |
| A manual run on a tag with `dry_run` cleared | A draft, as for a pushed tag |

### What a release holds

| File | Built as |
|---|---|
| `fps-agent-<version>-linux-x86_64` | `cargo build --release --locked --target x86_64-unknown-linux-musl -p fps-agent`, stripped, checked to be static, to allocate with jemalloc, to come from the compiler of `rust-toolchain.toml`, and on a tag to report its version |
| `fps-controller-<version>-linux-amd64` | `go build -trimpath -ldflags "-s -w -X main.version=<version>"` with `CGO_ENABLED=0`, checked to be static, and started with `-version`, which must print the stamped version. It holds the web UI, which `controller/build-ui.sh` builds first |
| `fps-<version>-linux-amd64` | The command line tool, built as the controller is, and checked to print the version with `--version` |
| `fps-module-<name>-<module version>.tar.gz` | One archive for each module that `tools/release/modules.sh` prints, with its manifest at the root, as `POST /v1/modules` takes it, and without build output. The module version comes from the manifest. The archive is reproducible for one commit |
| `fixingpoint-<version>.tar.gz` and `fixingpoint-<version>-py3-none-any.whl` | `python -m build` in `sdk/python/`. The version is the one in `pyproject.toml`, and on a tag the job fails when it differs |
| `fps-notices-<part>-<version>.txt` | `tools/release/third_party_notices.py`, the licences of the third party code in the agent, the controller, the command line tool and the UI |
| `fixingpoint-<version>-linux-x86_64.tar.gz` and `fixingpoint-linux-x86_64.tar.gz` | The bundle, which is the one file that most users download: the three programs, the modules as plain trees, the notices, a short `README.txt`, and a `SHA256SUMS` of its own, in one directory `fixingpoint/`. `tools/release/bundle.sh` packs it from the files above, and the same parts give the same bytes. The name without a version makes `releases/latest/download/fixingpoint-linux-x86_64.tar.gz` work. `tools/release/test_bundle.sh` uses it as a person does who is not root: unpack, `fps up`, `fps demo`, `fps down` |
| `SHA256SUMS` | `sha256sum` of every file above, checked with `sha256sum -c` before upload |

The agent links jemalloc on x86_64 Linux (AGT-33), so every machine that builds it needs `make` and a C compiler, and for the static build `musl-gcc` (`musl-tools`). The `ubuntu-24.04` runners and the pinned `rust` image hold `make` already. Build from inside the checkout: `.cargo/config.toml` holds the settings of jemalloc.

The release notes are written by hand, one file for each version: `docs/release/v<version>.md`. A tag without its file fails, a pre-release uses the file of its version, and a dry run of a branch shows the newest file. The workflow runs no module signing. CTL-11 signs module archives in the registry when it publishes an index.

### Rules that keep the release safe

- Every job runs on `ubuntu-24.04` of GitHub. The repository is public, so no release job may use the self hosted `fps-bench` runner.
- The workflow has no `pull_request` trigger. It holds `contents: read` everywhere except the `publish` job, which holds `contents: write`, runs no repository code, and only downloads the checked bundle and calls `gh release create`.
- Tag names reach scripts through `env`, never inside `run:` text.
- It uses only `actions/*` and `dtolnay/rust-toolchain`, pinned like the other workflows. A third party action must be pinned by commit.

### Cutting a release

1. Bump the version: `Cargo.toml` with `Cargo.lock`, and `sdk/python/`. Write `docs/release/v<version>.md` and the section of `contracts/CHANGELOG.md`.
   Then, as the last change before the tag, check the modules with `tools/release/module_versions.py --ref v<last version>` and note them with `tools/release/module_versions.py --write <version>`. An update installs a module only when its version is new, so the job `ops` fails from then on when a module changes and keeps its version.
2. Run the workflow by hand on `main` with `dry_run` set and `dry_version` set to the version, and inspect the artifact `release-<version>`. Update an install of the last release with it, and make a new one.
3. Measure the agent file of that dry run on the reference host with `bench/qa06` (AF_XDP, throughput, 100,000 new sessions a second, 2,000,000 concurrent), and write its SHA-256 and the figures into the issue of the release.
4. Create and push an annotated tag on that commit, for example `git tag -a v1.0.0 -m "FixingPointSystem 1.0.0"` and `git push origin v1.0.0`. The workflow creates a draft, which only people with write access see.
5. Read the draft and press **Publish release**. The owner does this step.

### The virtual machine image

`release.yml` does not build the image. The workflow `.github/workflows/image-release.yml` does, by hand, for the commit or tag in its input `ref`: it builds the image, writes qcow2, raw, VHDX, VHD, and OVA as `fps-image-<version>-x86_64.<format>.zst` with one checksum file, decompresses and boots every one of them, and keeps the files as the artifact `image-release-files` for 14 days. It publishes nothing. An image has the version of the release only when `ref` is its tag.

A release of version 1 carries no image file, unless the owner decides otherwise. The image is a changed Ubuntu, and the [policy of Canonical](https://canonical.com/legal/intellectual-property-policy) asks for its approval before a changed Ubuntu is handed out under that name. A user who builds the image is not affected. To attach the files after a decision for it: run the workflow on the tag, download the artifact, `gh release upload v<version> fps-image-<version>-x86_64.*` to the draft, and say in the notes that `SHA256SUMS` does not cover them.
