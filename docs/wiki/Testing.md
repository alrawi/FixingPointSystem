# Testing

Every work package proves its behavior with tests that run without the packages around it. This page defines the test levels, where each level lives, how to write a modular test for a new component, and how regression tests protect fixed defects.

## Test levels

We use eight levels. Each package ships the levels that its workstream requires in the matrix below.

| Level | Purpose | Location | Runs in |
|---|---|---|---|
| Unit | One function or type, no I/O | Next to the code (`#[cfg(test)]`, `_test.go`, `test_*.py`) | Every pull request |
| Property | Invariants over generated inputs | Next to the code, with `proptest` or `hypothesis` | Every pull request |
| Contract | Code agrees with a contract file | `tests/` of the consuming package | Every pull request |
| Component | One package through its public interface with fakes for neighbors | `tests/` of the package | Every pull request |
| Integration | Several real packages in one process or host | `tests/integration/` | Every pull request when the runner allows it |
| End to end | Controller, agent, and harness over real sockets | `tests/e2e/` and `tests/gates/` | Pull requests labeled `e2e`, nightly, and gates |
| Realism | Generated traffic passes the eight realism checks | Module `fixtures/` and `realism/` | Module pull requests and nightly |
| Performance | Throughput, rate, and latency against baselines | `bench/` | Nightly on the owner host through the `nightly` job of `qa-bench.yml` once its self hosted runner is registered, and on request |

## Required levels by workstream

| Workstream | Unit | Property | Contract | Component | Integration | End to end | Realism | Performance |
|---|---|---|---|---|---|---|---|---|
| CON | | | yes | | | | | |
| OPS, QA | yes | | | yes | | | | |
| ENG | yes | yes | yes | yes | | | | yes |
| TRN, HST | yes | | | yes | yes | | | yes |
| AGT | yes | | yes | yes | yes | | | |
| CTL | yes | | yes | yes | yes | | | |
| CLI | yes | | yes | yes | | | | |
| MOD | yes | | yes | yes | | | yes | |
| RLM, CAP | yes | yes | | yes | | | | |
| IMG | | | | yes | | yes | | |
| UI | yes | | yes | yes | | yes | | |

## Commands

The root [`Makefile`](https://github.com/alrawi/FixingPointSystem/blob/main/Makefile) runs every check with one command and each workstream's checks with another. We run `make lint test` before every pull request.

```bash
make lint                 # every formatter and linter
make test                 # every fast level of every workstream
make test-con             # one workstream, here the contracts
make lint-ops test-ops    # the linters and tests of one workstream
make help                 # the registered targets

# Equivalent commands per language
cargo test -p fps-interp
(cd controller && go test -race ./...)
python3 -m pytest realism
```

The targets that exist today are listed below.

| Target | Runs |
|---|---|
| `lint-rust` | `cargo fmt --check` and `cargo clippy -D warnings` over the whole Cargo workspace |
| `lint-shell` | shellcheck on every tracked `*.sh` file |
| `lint-deny` | `cargo deny check`, skipped with a notice when cargo-deny is missing |
| `lint-ops` | `tools/plan/plan.py check`, `render --check`, and `lint` |
| `lint-ctl` | `gofmt -l`, `go vet`, and `golangci-lint run` over the controller, skipping golangci-lint with a notice when it is missing |
| `test-con` | the contract validator and its tests |
| `test-ctl` | `go test -race ./...` over the controller, including the configuration store fixtures in `controller/internal/store/testdata/`, the registry tests, the agent manager tests with `controller/internal/fakeagent` as the fake for agent neighbors, the REST layer and capabilities contract tests, the binary end to end test `TestEndToEnd`, the metrics token tests `TestMetricsEndpointIsOpenByDefault` and `TestMetricsEndpointRequiresConfiguredToken`, the report goldens with criterion results including `TestGoldenLabeledReport`, `TestClientSideIsTheDefault`, `TestRunEvaluatorDecidesHistogramsByRunID`, the run reason tests of `runs/reasons_test.go`, the compiler goldens `pinned_port`, `small_pool`, and `module_settings`, the route coverage test of `internal/wiring`, the metrics aggregation tests, the check that the generated code in `controller/internal/api/` matches the contract, and the compiler goldens in `controller/internal/compiler/testdata/` |
| `test-ctl-trust`, `test-ctl-runs`, `test-ctl-captures` | fast loops over part of `test-ctl`: the signature checks at install and in plans of CTL-28 (registry, compiler, app, wiring); the run orchestrator with the throughput calibration test of CTL-24, which runs on the real agent manager and `fakeagent.Options.Traffic` since CTL-30 (a calibration test sets `engine_api` 0.2.0 or later); the captures API of CTL-14 against fake agents that break, corrupt, or refuse uploads, with the retention sweep of CTL-32 (`retention_test.go`); and `test-ctl-mixcontrol`, `test-ctl-bytemix` for the byte weighted mix control of CTL-12, whose fake agent sets bytes per session per scenario (`fakeagent.Traffic.BytesByScenario`) |
| `test-ops` | the plan and wiki tool tests and the Cargo workspace probe |
| `test-spk` | the Rust spike crates and the S4 translator tests |
| `test-capture` (workflow `eng-capture`) | `FPS_REQUIRE_CAPTURE_TOOLS=1 cargo test -p fps-capture --test capture`: tshark parses the synthesized pcapng streams and decrypts TLS sessions from the embedded secrets and from the sidecar key log; the workflow also runs `cargo test -p fps-runtime --test capture`, which captures real TCP sessions of the runtime (ENG-19) |
| `lint-cap`, `test-cap` (workflow `cap`) | ruff, `mypy --strict`, and pytest for the capture session extraction of CAP-01 on captures the tests write themselves; no root and no external tools |
| `lint-cli`, `test-cli` (workflow `cli-go`) | gofmt, vet, golangci-lint, and `go test -race` for the `fps` client of CLI-02; `cli/e2e` builds `fps-controller` and the test helper `fps-fakeagent` and drives every command against them, so it needs the Go module proxy |
| workflow `image` | the CI boot test of IMG-04: builds the image with Packer on a hosted runner, boots the all in one role under KVM (TCG as a fallback), runs the boot checks and a short HTTP and DNS run through the image's own mutual TLS agent, and uploads the logs and a job summary; with KVM it boots the profiles `virtio`, `secureboot` (UEFI with Secure Boot), `vmware-vmxnet3` and `vmware-e1000` (the devices of VMware under QEMU, which is no test on VMware), and `make test-img` checks the choice of the management port and of the cloud-init datasource offline (IMG-08) |
| workflow `shipped-agent` | the agent as `release.yml` builds it (AGT-33): static musl, started with jemalloc and the settings of `.cargo/config.toml`, and a session rate held over AF_XDP on a veth pair of a hosted runner. No result of a tier: with 4 vCPUs the build without jemalloc held 40,000 a second too, so the check of the start line and of the symbol `_rjem_malloc` in the binary is what guards against #915 (the line alone shows that jemalloc is linked and not that it is in use, #927), and the T1 stage of Gate 3 refuses any other build |
| workflow `containers` | the container lab of IMG-05: builds the controller and agent images on a hosted runner, runs the compose lab with two agents that enroll over HTTPS and register over mutual TLS, and passes a short HTTP and DNS run between them; `make test-img` runs the static checks of `image/containers` |
| workflow `openapi-breaking` | the OpenAPI breaking check of CON-16: oasdiff compares the REST contract with the base commit, and the fixture tests under `tools/contracts/` prove an additive pair passes and a breaking pair fails |
| workflow `cli-sdk` | `cd sdk/python && python -m pytest -q` against a stub server built from the OpenAPI document, `python scripts/generate_client.py --check` for the currency check, plus ruff and `mypy --strict`, on Python 3.10 and 3.12 |
| `test-mod-content` | `cargo test -p fps-module-content`, including the duplicate ratio over 10,000 bodies per generator type |
| `lint-qa` | gofmt, go vet, and golangci-lint on the Go golden file helper, and ruff and `mypy --strict` on the Python one, each skipped with a notice when its tool is missing |
| `test-qa` | the match, mismatch, and update tests of the three [golden file helpers](#golden-files) |
| `lint-qa` | shellcheck on the harness scripts, and ruff and mypy on its Python helper when they are installed |
| `test-qa` | the unit tests of the harness pcapng helper |
| `e2e-qa` | the namespace harness self test, which needs root |
| `test-agt` | `cargo test -p fps-agent`, the capability detection tests against fake system roots, the `agent.proto` mirror test, and the controller session tests of `tests/session.rs` against a fake controller, the redial policy tests of `tests/redial.rs`, and the kernel check and exit code tests of `tests/exit_codes.rs`, the mutual TLS tests of `tests/mtls.rs`, and the capture download tests of AGT-09 (`tests/run_control.rs` resumes a download at an offset and checks the digest; `src/control.rs` covers offsets, refusals, and retention); `test-agt-redial` runs the redial tests alone. `tests/memory_cgroup.rs` (bug #765) needs root and a memory cgroup that it may create, and says that it skips without them, so CI does not run its body: `sudo -E cargo test -p fps-agent --test memory_cgroup -- --nocapture` |
| `test-agt-controller` | the real `fps-controller` against the real agent over loopback with `engine/fps-agent/tests/controller_e2e.sh`, which needs Go, curl, tar, python3, and openssl but no root, and covers enrollment, mutual TLS, a wrong CA, revocation, and a new enrollment (AGT-08); the `agt` workflow runs it |
| `test-eng` | every crate under `engine/`, such as `fps-flow` with its Rust and Python loader parity fixtures, `fps-interp`, `fps-runtime`, `fps-sched`, `fps-stats`, `fps-hosts`, and `fps-backend-kernel`, see [Engine](Engine.md); it includes `fps-backend-afxdp`, whose test `tests/veth.rs` runs AF_XDP queues over veth pairs in the namespace harness. The test needs root, so it starts itself again through `sudo -n` as a normal user, skips with a message where neither works, and fails instead of skipping when `CI=true` or `FPS_REQUIRE_AFXDP=1` (TRN-11) |
| `lint-rlm` | `ruff format --check`, `ruff check`, and `mypy --strict` over `realism/` |
| `test-rlm` | the realism runner tests, including the ndpiReader, tshark, and Zeek tests when the tools are installed; CI installs the tools with `realism/ci/install-tools.sh` and the one Zeek version pinned in `realism/ci/zeek.version` |
| `lint-mod-http1`, `test-mod-http1` | the http1 module manifest, its native functions, and its golden transcripts |
| `e2e-mod-http1` | the http1 fixture capture and score in the namespace harness, as root |
| `lint-mod-dns`, `test-mod-dns` | the dns module manifest, its native functions, and its golden transcripts |
| `e2e-mod-dns` | the dns fixture capture and score in the namespace harness, as root |
| `e2e-rlm-modules` | a fresh capture and score of every native module in the namespace harness, as root; the `realism` workflow runs it for the modules a change touches |
| `lint-ui`, `test-ui` | the web UI linters, unit tests, bundle budget, license check, and client currency check |
| `e2e-ui` | the Playwright browser tests of the web UI, outside `make e2e` because they need a browser; `e2e-ui-controller` runs the same browser tests against a real controller with fake agents, which serves the UI itself (UI-07, CTL-57), in the job `controller-browser` of the workflow `ui` |
| `lint-qa-bench`, `test-qa-bench` | ruff and mypy over `bench/`, and the tests of `bench/compare.py` and `bench/s1_adapter.py`, and `bench/qa06/test_qa06.py` (the QA-06 runner, its presets, memory bound levels, memory per side, `--refine`, the compared level over repeats, extended ladders, the 120 s step down, and `bench/qa06/publish.py` with its joins and carried logs, and the tolerant agent log parser, with a fake agent; no benchmark, and a root-only veth round trip that skips without root) |
| `bench-s1` | a real spike S1 run compared with the S1 baseline, outside `make test` |
| `lint-trn`, `test-trn` | the kernel backend profile tooling |
| `e2e-trn` | the OS profile capture test in the namespace harness, as root, after `make build-trn-probe` |
| `e2e-hst` | the kernel port setup tests in the namespace harness, as root |

The root `Makefile` never changes. It includes every file under `mk/`, and each workstream area owns one of them, for example `mk/ctl.mk` or `mk/qa-harness.mk`. A file appends its targets to `LINT_TARGETS` and `TEST_TARGETS` and delegates to the workstream's own commands, so parallel packages never edit the same file. The Rust workspace takes its members from the globs `spikes/*`, `engine/*`, and `modules/*/native`, and the crate `modules/_template/native` keeps the module glob matching, so a new crate needs no edit to the root `Cargo.toml`. The `test-ops-workspace` target proves this on every run. Every Go module builds on its own because the `Makefile` and the workflows set `GOWORK=off`, so a new module needs no edit to `go.work`. End to end targets append to `E2E_TARGETS` in the same way, and `make e2e` runs them. These targets need root, so `make test` leaves them out and an agent runs `sudo make e2e`.

```make
# CTL controller
LINT_TARGETS += lint-ctl
lint-ctl:
	cd controller && go vet ./... && golangci-lint run

TEST_TARGETS += test-ctl
test-ctl:
	cd controller && go test -race ./...
```


Fast levels finish within five minutes on a CI runner. A test that needs longer moves to the end to end or performance level.

## Writing a modular test

A modular test checks one package through its public interface and replaces every neighbor with a fake that the neighbor's own package publishes. We follow five steps.

1. **Name the seam.** Find the trait, interface, or contract file that sits between the package and its neighbor in the seam table of the [Implementation Plan](Implementation-Plan.md).
2. **Use the published fake.** Each seam owner ships a fake next to the interface, for example the in memory duplex in `engine/fps-io` and the fake agent in `controller/internal/fakeagent`. Do not write a private fake when a published one exists.
3. **Fix the inputs.** Use a fixed seed, an injected clock, and fixture files under `testdata/`.
4. **Assert observable behavior.** Check outputs, counters, bytes on the wire, and error variants. Do not assert private fields.
5. **Name the test after the behavior.** For example, `expect_pattern_consumes_through_first_match`.

The Rust example tests the interpreter against a scripted server over the in memory duplex.

```rust
#[tokio::test]
async fn expect_pattern_consumes_through_first_match() {
    let (client_io, mut server_io) = fps_io::memory::duplex(64 * 1024);
    let program = compile_client(r#"
        - send: "GET / HTTP/1.1\r\n\r\n"
        - expect: { pattern: "\r\n\r\n", timeout_ms: 1000 }
    "#);
    let server = tokio::spawn(async move {
        read_until(&mut server_io, b"\r\n\r\n").await;
        server_io.write_all(b"HTTP/1.1 200 OK\r\n\r\nextra").await.unwrap();
    });
    let outcome = run_session(&program, client_io, test_context(42)).await;
    assert_eq!(outcome.result, Ok(()));
    assert_eq!(outcome.consumed, 19); // through the first "\r\n\r\n", not "extra"
    server.await.unwrap();
}
```

The Go example tests the orchestrator against fake agents with a table of state transitions.

```go
func TestRunStateTransitions(t *testing.T) {
	tests := []struct {
		name   string
		agents []fakeagent.Behavior
		want   run.State
	}{
		{"all agents finish", []fakeagent.Behavior{fakeagent.Finish, fakeagent.Finish}, run.Completed},
		{"one agent crashes", []fakeagent.Behavior{fakeagent.Finish, fakeagent.CrashAfter(2)}, run.Failed},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			o := newTestOrchestrator(t, tc.agents...)
			id := o.Start(context.Background(), testConfig(t))
			if got := o.Wait(id); got != tc.want {
				t.Fatalf("state = %v, want %v", got, tc.want)
			}
		})
	}
}
```

## Testing a new module

A module package proves five things with tests inside its own directory.

1. **The module validates.** The module's `lint-mod-<name>` target passes. It runs `tools/contracts/validate.py --modules` on a parent directory that holds only the module, because the validator treats each subdirectory of the given directory as a module.
2. **Client and server agree.** An interpreter test runs every scenario with both sides over the in memory duplex and checks success counters.
3. **Bytes stay stable.** A transcript test renders each scenario with seed 42 and compares the bytes in both directions with golden files in `tests/testdata/`.
4. **Traffic looks real.** The fixture capture from a harness run passes every realism check that applies to the module, and `fixtures/expected.yaml` records the expected labels.
5. **The byte estimates hold.** A test named `default_parameters_move_the_expected_bytes` runs the scenarios at the default parameters and fails at a difference of 2 percent or more from `expected_bytes` (MOD-25, see [Module Development](Module-Development.md)).

```text
modules/dns/tests/
  scenarios.rs                   client and server over the in memory duplex
  transcript.rs                  golden byte transcripts
  testdata/lookup.seed42.c2s.bin
  testdata/lookup.seed42.s2c.bin
modules/dns/fixtures/
  lookup.pcapng                  produced by tests/harness, synthetic only
  expected.yaml                  application label and realism thresholds
```

## Regression tests

A regression test pins a defect that once escaped. We apply five rules.

1. **Test first.** The fix pull request adds a test that fails on the old code. The pull request description shows the failing output.
2. **Name the issue.** The test name or a comment cites the issue number, as in `regression_142_chunked_last_byte`.
3. **Keep it at the lowest level.** A defect found in an end to end run gets a unit or component test that reproduces it, when such a test can reproduce it.
4. **Never delete without a reason.** Removing a regression test requires a sentence in the pull request that explains why the behavior no longer applies.
5. **Guard performance too.** A fixed performance defect adds or tightens a baseline under `bench/baselines/`.

Golden files form the second regression layer. Compiler output, plan output, report output, and module transcripts are compared with files under `testdata/`. A change to a golden file must be intended.

```bash
UPDATE_GOLDEN=1 cargo test -p fps-flow   # rewrite golden files
git diff --stat -- '*testdata*'          # review every changed file
```

A pull request that changes golden files explains each change in its description, and the reviewer checks the diff. The [golden file helpers](#golden-files) give every language the same switch and the same failure message.

Benchmark baselines form the third layer. `bench/compare.py` fails a run that regresses beyond the tolerance of each metric, which is 10% by default. Baselines change only in a pull request that names the host and explains the change.

## Golden files

We compare rendered output with golden files through one helper per language under `tests/golden/`. The three helpers follow four rules.

1. **One switch.** A helper rewrites a golden file only when `UPDATE_GOLDEN` equals `1`. Any other value, including an empty one, compares and never writes.
2. **Write only on change.** In update mode a helper writes a file only when its content differs, and it creates missing directories. An unchanged file keeps its modification time, so `git status` shows only real changes.
3. **Fail with a readable diff.** A mismatch fails the test with the path of the golden file, the hint to rerun with `UPDATE_GOLDEN=1`, and a unified diff from the golden file to the output. Content that is not UTF-8 gets the byte lengths, the first differing offset, and 16 bytes of hex from each side.
4. **A missing file fails.** Compare mode reports a missing golden file as a failure, so a test cannot pass before someone records its output.

The Rust crate `fps-golden` is a workspace member. A crate adds it as a development dependency and calls the macro, which resolves the name under the crate's `tests/testdata/`.

```toml
[dev-dependencies]
fps-golden = { path = "../../tests/golden/rust" }
```

```rust
#[test]
fn plan_renders_stable_json() {
    let json = render_plan(&test_plan(42));
    fps_golden::assert_golden!("plan.seed42.json", json);
}
```

The function `fps_golden::assert_golden(path, output)` takes any path, and `fps_golden::check(path, output, mode)` returns a `Result` for tests that inspect the failure.

A Go module that imports `github.com/alrawi/FixingPointSystem/tests/golden/go` adds a `replace` line that points at `../tests/golden/go`, because builds run with `GOWORK=off`. `golden.Assert` resolves the name under the package's `testdata/`, which is the working directory of `go test`.

```go
import golden "github.com/alrawi/FixingPointSystem/tests/golden/go"

func TestPlanRendersStableJSON(t *testing.T) {
	golden.Assert(t, "plan.seed42.json", renderPlan(testPlan(42)))
}
```

`golden.AssertString` takes a string, `golden.AssertFile` takes any path, and `golden.Check` returns errors that match `golden.ErrMismatch` and `golden.ErrMissing` with `errors.Is`.

The Python helper is the `golden` fixture in `tests/golden/python/fps_golden.py`. A test directory imports the fixture in its `conftest.py`, because pytest rejects `pytest_plugins` in a conftest below the rootdir. The fixture resolves the name under `testdata/` next to the test file and accepts `str` or `bytes`.

```python
# realism/conftest.py, one level below the repository root
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tests" / "golden" / "python"))
from fps_golden import golden

__all__ = ["golden"]
```

```python
def test_plan_renders_stable_json(golden):
    golden.check("plan.seed42.json", render_plan(test_plan(42)))
```

We record or refresh golden files with the switch and then review every changed file before we commit.

```bash
UPDATE_GOLDEN=1 cargo test -p fps-flow
UPDATE_GOLDEN=1 go test ./...
UPDATE_GOLDEN=1 python3 -m pytest realism
git diff --stat -- '*testdata*'
```

## Determinism and flaky tests

Tests use fixed seeds, injected clocks, and loopback or namespace networks. A test that depends on real time uses generous limits and asserts ranges. A test that needs exact local ports picks a free block inside `ip_local_port_range` at run time and retries on `EADDRNOTAVAIL`, because a fixed block can be taken by any socket (bug 669).

A flaky test is a defect. The agent that observes it opens a `type:bug` issue with the label `flaky`, marks the test as ignored with a reference to the issue, and continues. The quarantine lasts at most one week before the test is fixed or removed with the owner's approval.

## Coverage

We measure line coverage on changed packages with `cargo llvm-cov`, `go test -cover`, and `pytest --cov`. New library code should reach 80% line coverage. Coverage is a review signal, and a reviewer may accept less when the uncovered code is error handling that tests cannot reach without fault injection.

## Test data rules

Test data is synthetic, small, and licensed with the repository. Captures that contain personal data, credentials, or third party content never enter the repository. Fixture captures under `modules/*/fixtures/` stay below 1 MB each.

## CI workflows

Each workstream owns one workflow file, `.github/workflows/<workstream>.yml`, so packages add CI jobs without editing a shared file. The file [`ops.yml`](https://github.com/alrawi/FixingPointSystem/blob/main/.github/workflows/ops.yml) is the first instance and the template for the others. The repository wide jobs for contracts, Rust, licenses, and shell scripts stay in `ci.yml`.

A workstream workflow follows six rules.

1. **Name it after the workstream.** The workflow `name` is the workstream, as in `ctl`, and the job id names the level, as in `test`. The file usually carries the same name, as `ops.yml` does. The controller workflow is `controller.yml` at the owner's request.
2. **Run the make targets.** The job installs its toolchains and then runs `make lint-<ws> test-<ws>`, so CI and agents run the same commands.
3. **Filter by paths.** The `push` and `pull_request` triggers list the workstream's catalog paths and the area's own `mk/` file and workflow file, and `Cargo.toml` and `Cargo.lock` for Rust areas. The workflow file is named after the area, for example `qa-golden.yml` or `qa-harness.yml`, so two packages never create the same file.
4. **Pin the toolchain.** Go and Python versions are explicit, and Rust uses the stable toolchain as in `ci.yml`.
5. **Grant least privilege.** The workflow sets `permissions` to `contents: read` unless a job must write.
6. **Keep slow levels apart.** End to end, realism, and performance jobs live in their own workflow files with the triggers that the levels table names, so the fast workflow stays within five minutes.

**Realism tools in CI.** `realism/ci/install-tools.sh` installs tshark and Zeek and builds the pinned nDPI 4.14 (`realism/ci/ndpi.version`, by tag and commit) with `realism/ci/build-ndpi.sh`, because the Ubuntu nDPI 4.2.0 has no HTTP/2. The module workflows check the decrypted view of their TLS fixtures with the shared `python3 -m realism decrypted --pcap F --labels L` (RLM-12), whose labels live in `realism/examples/decrypted/`.

**A protocol without a capture.** A module that has functions but no scenarios yet proves them by writing the encoded messages into a pcap file in a test and running tshark over it, as `modules/smb2` does (MOD-12). The test skips itself without tshark, and the module workflow installs tshark and sets `FPS_REQUIRE_CAPTURE_TOOLS=1`, so it cannot skip in CI. The transport check tests of the realism runner (`realism/tests/test_transport.py`, RLM-09) need no tool, and `make test-agt-controller` needs the `ssh` module tree since AGT-17.

**Flake findings of batch 26.** The capture stop of `run_control.rs` counted sessions still open at the stop as dropped, so tests quiesce a run before they stop a capture (AGT-18). Seeded `rand_int` data ports repeat across runs, so a narrow port range makes two instances meet one listener; the ftp tests use 53000 to 62999 (AGT-18, runtime fix ENG-26). The image boot test waits for a stable agent session before its first run, because the controller sends nothing on an idle session (IMG-07, controller fix CTL-40), and on pull requests it boots three times and once with an unreachable controller. `qa-gate1` and the gate job of CTL-39 each failed once on a single http1 parser error and passed on rerun.

**Findings of batch 27.** The Gate 1 parser error flake was a reused TCP 5-tuple: `http1/single_fetch` lets the server close first, the client reuses a source port, the runner joins two connections into one session, and Zeek raises `premature_connection_reuse`. The suite now writes its parser findings as files in every run and runs three times in a row on pull requests (QA-09). Since QA-10 it has no reuse rule of its own: the realism runner leaves that weird out of a session with more than one connection (RLM-17), and the suite passes the parser error check only when the realism report says it passed. The controller sends the response headers as soon as an agent session opens (CTL-40), so the image boot gate finds the first session stable. `make test-agt-controller` needs the `smb2` module tree since AGT-19, and generated traffic passes nine realism checks since RLM-14 (`realism/tests/test_messages.py`).

**Since batch 28.** The realism runner's `realism/tests/test_check_metrics.py` pins the metric series of every check kind (RLM-17). The module workflows mod-ntp, mod-mqtt, mod-ldap and mod-hls lint and score their fixtures; mod-ldap also runs its tshark test with `FPS_REQUIRE_CAPTURE_TOOLS=1`. `make test-agt-controller` runs a SIP call with RTP through the real agent (AGT-20).

**Since batch 29.** `realism/tests/test_hosts.py` covers the host identity check and needs no tool (RLM-10). `controller/internal/report/realism_con23_test.go` maps every case of `contracts/examples/realism/check-metrics.yaml` through the CON-23 table (CTL-42), so a new check kind in the examples needs its count raised there. The enrollment test in `engine/fps-agent/tests/mtls.rs` holds renewals until the test releases them (AGT-15). Two flakes recurred in this batch: two tests of `engine/fps-runtime/tests/instances.rs` (`mixed_session_runs_with_one_data_connection_per_transfer` and `concurrent_instances_that_draw_the_same_data_port_all_succeed`, ENG-28), and the http2 module capture that recorded 39 of 40 TLS sessions (MOD-23). The UI workflow now also runs on `realism/schema/**`, because the OpenAPI document references the report schema.

**Since batch 30.** `realism/tests/test_packet_gaps.py` covers the packet gaps of the temporal check and needs no tool (RLM-15). The http2 module reads its capture with plain tshark, because the runner decodes the labelled TLS ports (MOD-23, RLM-18; MOD-24 removed the wrapper). The sip_rtp module has no `rtp_check.py` any more: its pacing is a `temporal.packets` label, and its unit tests are `modules/sip_rtp/fixtures/test_packet_labels.py` and `test_zeek_check.py` (MOD-24). `engine/fps-runtime/tests/instances.rs` keys client SYNs by the four tuple, since the kernel may reuse a source port towards another destination port, and both instance tests now print the failed series of a flow before they count successes (ENG-28; the cause of the 16 of 32 failure is not proven). `qa-gate2` failed once on 10 tshark and Zeek findings in its mix stage on a pull request that did not touch the parsers, and passed on a full rerun (QA-11).

**Since batch 31.** `realism/tests/test_http_rungs.py` checks the request cadence and the bytes per rung of HTTP playbacks against the hls fixture and needs no tool (RLM-22). `realism/tests/test_expected_findings.py` checks the expected parser findings of the labels, with one test that runs the real tshark and skips without it (RLM-20). `realism/tests/test_port_collision.py` checks the port collision rule of the parser error check, with one test that runs the real tshark and skips without it (RLM-19). `realism/tests/test_deliver.py` checks the report delivery of `python3 -m realism score --attach-run` against a fake controller and needs no tool (RLM-16). `make lint-mod-template` and the `mod-template` workflow prove that `modules/_template/` validates, so the [Module Development](Module-Development.md) guide never starts a reader from a broken module (MOD-26). A failed parser error check of the Gate 2 suite now prints each finding in the job log, `tests/gates/gate2/mix_findings.py` writes them to `mix/parser-findings.json`, and the mix stage does not count a tshark finding whose client port is bound to another dissector (QA-11). The artifacts of qa-gate2 are overwritten on a rerun, so the report job never judges an earlier attempt. One http2 module realism job failed once on 3 tshark parser errors and passed on rerun, which fits the port collisions QA-11 found (RLM-19).

**Since batch 32.** Every first party module with scenarios has a guard test `default_parameters_move_the_expected_bytes` that fails when a scenario moves 2 percent more or less than its `expected_bytes` (MOD-25). `tools/contracts/test_contracts.py` compares the reserved names and the license lists of `validate.py` with the Go source of the registry, so the two cannot drift (CON-30). `realism/tests/test_decrypted.py` builds a ClientHello split after 1 and 4 octets on port 8443, which the decrypted view now finds (RLM-18). The Gate 2 report shows the last calibration step of the client run (QA-12).

**Since batch 33.** `engine/fps-runtime/tests/raw.rs` sends the exact bytes of a `raw` action in a strike module and refuses the action in every other module type (ENG-29). `modules/sip_rtp/fixtures/test_packet_labels.py` shows that the packet gap labels of the module fail a call jittered by up to 14 ms (MOD-24). `realism/tests/test_expected_findings.py` covers declared, missing, and undeclared parser findings (RLM-20). The registry tests refuse the module names `profiles`, `dist`, and `all` and an `expected_bytes` key that names no scenario (CTL-50). The `rust` job of CI stopped at `cargo fmt --check` on every pull request from the end of batch 32 until PR #533, because the stable rustfmt changed how it formats macro arguments, so clippy and the workspace tests did not run in CI in that time. The local tests of each package ran them.

**Since batch 34.** The engine tests count one session per scenario instance and keep the capture counts per connection in constants of their own (ENG-30, `engine/fps-runtime/tests/instances.rs`, `datagrams.rs`). `realism/tests/test_decrypted.py` scores STARTTLS captures of smtp and imap whose ClientHello is split (RLM-21). qa-gate2 runs on the bytes basis with no waiver (CTL-49); one run failed on the Zeek weird `event_queue_overflow_drain` at the end of the mix capture and passed on rerun (QA-13).

**Since batch 35.** `realism/tests/test_expected_findings.py` holds each session of a rule with `expect_every_session` to its declared findings, with one test on the real tshark that skips without it (RLM-23). `modules/hls/fixtures/test_temporal_labels.py` replaces `test_hls_check.py`, and `realism/tests/test_http_rungs.py` keeps the bit rates that `hls_check.py` recorded (MOD-31). `tests/gates/gate2/test_zeek_gate2.py` checks the Zeek wrapper of the mix (QA-13). Flakes seen in the batch, each passing on rerun: the `conn_churn` scenario of the strike fixture captured 25 of the 32 churn connections of its last instance, so the session structure check failed (twice, in qa-gate2 `modules` and in `module (strike)`); the http2 decrypted view of the `harness` job and of the qa-gate2 `modules` job counted twice the expected HTTP/2 messages in a session (twice); `ui` `Runs.test.tsx` failed "reconnects with Last-Event-ID after a dropped stream" once; and `engine/fps-backend-kernel/tests/loopback.rs` failed `port_range_limits_sessions_per_destination_and_shares_ports_across_destinations` once.

**Since batch 36.** `test-eng` and the `rust` job of `ci.yml` run the tests of `engine/fps-tcp`: `tests/kernel.rs` drives the kernel reference stack through `SessionIo`, `tests/workloads.rs` runs the bench workloads (TRN-17), and `tests/own.rs` runs the own stack over a lossy link in about 3 s, with no root (TRN-18). The crate also has the bench command `tcp_bench`, see [Transport](Transport.md#tcp-stack-bench-harness); its results are not a CI check. The `controller-browser` job of `ui.yml` runs the browser suite against a real controller (`make e2e-ui-controller`, UI-07). `controller/internal/multiagent/heartbeat_test.go` refuses an agent whose clock is 15 ms off (CTL-51), and `controller/internal/runs/multiagent_test.go` checks the same refusal through `POST /v1/runs` (409, no run, no command) and the exact totals of three agents above 2^32 (CTL-52). Bug #588 made every transport worker take one turn before it honors `stop`, which fixed the flaky `an_error_from_a_loop_ends_only_that_worker`. Bug #592 fixed the `Runs.test.tsx` reconnect flake, see the next paragraph. Batch 38 added `engine/fps-agent/tests/select.rs`, which tests backend selection on fake system roots and the boot failure of a forced backend the host cannot run, with no root, no network card, and no AF_XDP socket (AGT-22). It also added two DHCP tests in `engine/fps-hosts` (HST-04): `tests/dhcp_port.rs` runs the DHCP clients over the in memory frame pair with no root, and `tests/dhcp_harness.rs` runs them in the namespace harness as root or through `sudo -n`, in the `rust` job of `ci.yml`. Set `FPS_REQUIRE_DHCP=1` (or `CI=true`) to make it fail instead of skip. `controller/internal/agents/rest_report_test.go` checks the agent report of CTL-53 against the OpenAPI contract: the selected backend, the fallback of an older agent to its first backend, and the XDP mode of each port.

**Streams and history reads in UI tests.** A test that draws both a stream and a history read waits until the answer of the read is on screen before it asserts that no tick is missing, because the read answers some milliseconds after the first event of a connection. A mock stream sends every tick since its last one when its timer fires late, because the contract promises one event per tick. Bug #592 found both causes behind the `Runs.test.tsx` flake above, together with a real race in `useRunMetrics.ts`: a tick could pass between the history read and the first event of a new connection.

**Since batch 39.** The own stack lives in `engine/fps-tcp-own` (decision record [0014](../decisions/0014-user-space-tcp-stack.md)), the per queue loop of the AF_XDP backend in `engine/fps-datapath`, and user space UDP in `engine/fps-udp-own`. Tests that need no root: `cargo test -p fps-datapath` (in memory lanes), `cargo test -p fps-udp-own`, `cargo test -p fps-datapath --test udp_memory`, `cargo test -p fps-tcp --test interop_smol` (the own stack against smoltcp over the TRN-22 impairment model), and `cargo test -p fps-tcp --test bottleneck` (the own sender in a short bottleneck queue, about 6 s, bug #652). Tests that run as root or through `sudo -n` on a veth pair: `cargo test -p fps-backend-afxdp` runs `datapath_veth` (TRN-27; `FPS_DP_SESSIONS`, `FPS_DP_HOLD`, `FPS_DP_CONCURRENCY`, `FPS_DATAPATH_RESULTS`), `cargo test -p fps-tcp --test interop_kernel` runs the own stack against the kernel, with `sch_netem` for the 1 percent loss rows (TRN-26; `FPS_INTEROP_RESULTS`; the rows without SACK and the TRN-34 baseline row (bottleneck with tail drop) pin the kernel peer to CUBIC, because a BBR kernel stalls without SACK on its own and its retransmission baseline of 100 to 140 makes the TRN-34 bound meaningless (bugs #699 and #732), and every row that pins the kernel to CUBIC has a 9 Mbit/s goodput floor in both directions, bugs #699 and #731; the TRN-34 row compares the median of three pairs per run, own <= 2 x kernel + 8 and own goodput >= 0.9 x kernel, bug #732 R3; every row prints the tbf drops and the own sender's diagnostics from `HostCounters::slow_start`; `FPS_INTEROP_ONLY` takes full row names separated by `;` and runs only those; the test removes stale `fpsix*` namespaces at its start, so two runs must not overlap), `cargo test -p fps-datapath --test dns_scenarios` runs the dns module and the loss workload over the datapath, over IPv4 and IPv6, in memory and on the veth pair (TRN-29, TRN-30; `FPS_DNS_REPS`, `FPS_LOSS_PPM` frames lost per million, default 20,000, `FPS_LOSS_KIB`, default 512, and `FPS_DNS_RESULTS`). A kernel without IPv6, as in some sandboxes, cannot run its kernel server test over IPv6, which then fails under `CI=true`, and `cargo test -p fps-agent --test afxdp_veth` starts the agent's AF_XDP backend on a forced run, reads the bound mode of each socket (AGT-24), and runs the http1 and dns modules through the agent on the datapath for 3 seconds (AGT-25), once over IPv4 pools and once over IPv6 pools (AGT-28), and since AGT-31 also runs four workers on ports bridged in a second namespace with eight receive queues each, so frames land on foreign and receive only queues, and checks the handoff counters of every lane. `cargo test -p fps-agent --test datapath_transport --test datapath_run` cover the datapath transport of the agent with no root. `cargo test -p fps-agent --test stack_second` runs the loop of `fps-agent run` on in memory queues and checks one `stack second` line a second with the hub, thread and lane figures and the settings line of the measurement flags, with no root (AGT-32); `python3 -I -m pytest engine/fps-agent/tests/host/test_first_mover.py` tests the reader of those lines and is not run by CI. `cargo test -p fps-agent --test memory_guard --test memory_overload` test the memory guard with no root: refusals at the ceiling, the process brake under an open loop that outruns completion (bug #772), and the starts that the open loop cap holds back, counted as refused (bug #780). `cargo test -p fps-agent --test afxdp_router` runs the agent on AF_XDP behind a namespace router with an empty neighbor table and checks that both arms resolve their gateway (AGT-26; root, `ip`, `sysctl`, `FPS_ROUTER_RESULTS`). `cargo test -p fps-datapath --test next_hop` tests the neighbor cache of the datapath with no root, and `--test router` runs the own stack over AF_XDP against a kernel peer behind a namespace router with no neighbor entry, over IPv4 and IPv6, as root (`ip`, `sysctl`, AF_XDP; `FPS_ROUTER_KIB`, `FPS_ROUTER_RESULTS`) (TRN-35). `cargo test -p fps-datapath --test handoff_bulk` runs bulk uploads over four lanes and eight receive queues while one lane stalls 5 ms every 25 ms, and checks that no frame is lost within the documented burst of the handoff ring, with no root (TRN-39), `cargo test -p fps-datapath --test handoff` runs lanes over the in memory spreading port of `fps_backend_afxdp::memory::spread_pair` with the handoff switch off and on, with no root (TRN-38), `cargo test -p fps-tcp-own --test send_outside_lock` holds a link whose send or flush blocks and checks that other callers of the stack still return (TRN-41 round 4), `cargo test -p fps-datapath --test lock_figures` and the `lockstat` unit tests of `fps-tcp-own` check the lock wait and hold of a stack by caller and the per second maxima, with no root (TRN-41 round 3), `cargo test -p fps-tcp-own --test steady_rate` runs an open loop of short sessions on memory ports for 45 s of a manual clock and a stall of the lane, and checks that the completed rate and the state of the stack (table, timer heaps, slots, live sessions) stay flat over the second half, with no root (TRN-41), `cargo test -p fps-backend-afxdp --test rxqueues_veth` binds every receive queue of a veth end and runs sessions over veth ports that deliver frames to foreign and receive only queues, as root or through `sudo -n` (TRN-38; `FPS_REQUIRE_AFXDP=1`). `cargo test -p fps-backend-afxdp --test promisc_veth` checks that an open port holds the promiscuous mode of its interface (`IFF_PROMISC` in sysfs) while one queue lives, releases it when the last queue drops, leaves it clear with `PortConfig::promiscuous` false, and keeps a mode that someone else set, as root or through `sudo -n` (bug #828). `cargo test -p fps-datapath --test dhcp_memory` runs leasing hosts on two lanes against a router thread that is also the DHCP server, and the lease timeout with no server, with no root, and `--test dhcp_harness` leases a client pool from a DHCP server in the router namespace of the QA-01 harness and runs own stack TCP sessions from the leased addresses to the static server pool, as root or through `sudo -n` (`ip`, AF_XDP; `CI=true` and `FPS_REQUIRE_AFXDP=1` turn its skip into a failure) (TRN-37). `cargo test -p fps-agent --test afxdp_dhcp` runs `dhcp_clients.yaml` through an agent forced onto AF_XDP with a DHCP server in the router namespace, and checks that every client address the server arm saw is leased and none is in the virtual pool 240.0.0.0/4 (AGT-23; root or `sudo -n`, `ip`, AF_XDP; it honors `CI=true` and `FPS_REQUIRE_AFXDP=1`). Both run in the `rust` job of `ci.yml`. A test that stops a datapath right after a write must first read the peer's end of the stream, or the data still in the send buffer is lost. The realism run of http1 on AF_XDP is `sudo engine/fps-datapath/realism/http1-afxdp.sh target/debug/fps-agent OUT` (TRN-12): it runs the ten http1 scenarios through the agent forced onto AF_XDP between two veth pairs, records both directions, and scores conformance, parser errors, and encryption like the kernel run, in about 15 seconds. It needs `ip`, `ethtool`, `tcpdump`, `editcap`, `ndpiReader`, `tshark`, and PyYAML (Zeek for the Zeek parser). The `afxdp` job of `mod-http1.yml` runs it. `sudo engine/fps-datapath/realism/module-afxdp.sh MODULE target/debug/fps-agent OUT` records a module through the agent on AF_XDP and scores it like the kernel run of the module (every first party module with scenarios). It needs ip, ethtool, tcpdump, editcap, ndpiReader (4.14 for http2), tshark, PyYAML, and Zeek for the Zeek checks, and takes 8 to 32 seconds for a module. The unit tests are `python3 -m pytest -q engine/fps-datapath/realism`. The `trn-afxdp-modules` workflow runs it for every module that passes, one job per module (TRN-36); no scenario is excluded since bug #689. The agent writes the TLS key log with `fps-agent run --keylog FILE` (AGT-27), so the job also decrypts every TLS session and scores the decrypted view. The `own-profiles` job of `trn.yml` runs `tools/ci/own-profiles.sh`, which writes a capture per OS profile of the own stack and scores each with the realism runner, as its own profile (must pass) and as another (must fail), with no root (TRN-28). `tests/profile_table.rs` of `fps-tcp-own` reads the profile table of [Transport](Transport.md) itself, so a change to that table fails the test until the stack follows it. `CI=true`, `FPS_REQUIRE_AFXDP=1` and `FPS_REQUIRE_NETEM=1` turn each skip into a failure, so the `rust` job of `ci.yml` runs them all; the `afxdp` and `interop` jobs of `trn.yml` keep their numbers as artifacts. On a veth pair, TX checksum offload must be off for the own stack, and the own stack sends no ARP requests, and since TRN-35 it resolves its next hop when `DatapathConfig::neighbors` is set, which the agent does from AGT-26. Absolute throughput and scale numbers come from the dispatch-only `tcp-bench.yml` on a hosted runner, because the agent sandbox is slower and noisier: the `scale` job alternates a branch with `main` on the own stack scale row, and the `loss` job runs the loss workload on the kernel, own and smoltcp stacks with extra arguments in `loss_args` (for example `--kernel-cc reno`).

**apt in CI.** Every apt call on a hosted runner goes through `tools/ci/apt-install.sh`, which sets `Acquire::Retries 3` and 20 s acquire timeouts, runs `apt-get update` and `apt-get install` under `timeout` (300 s and 600 s) with three attempts each, and after a failed update points `ubuntu.sources` at archive.ubuntu.com and security.ubuntu.com instead of the runner's mirror list; `tools/ci/test_apt_install.sh` tests it with stubs in the `scripts` job of `ci.yml`. Every job on a hosted runner has a `timeout-minutes` of about three times its slowest recent success, rounded up to 5 minutes between 15 and 60 (120 for the KVM job of `image.yml`), because on 2026-11-10 runner image 20261101.360 let `apt-get update` stall for six hours in 14 jobs (actions/runner-images#15040).

A path filtered workflow does not run on pull requests that miss its paths, and GitHub then reports a required check as pending. The owner therefore marks only `ci.yml` jobs as required checks, or marks a workstream job as required only after removing its path filter.

## Namespace harness

End to end tests run on the two arm namespace harness in [`tests/harness/`](https://github.com/alrawi/FixingPointSystem/tree/main/tests/harness), which QA-01 built. The harness connects a client namespace and a server namespace through a routing namespace that stands in for the device under test, so real sockets cross a forwarding hop on any Linux runner without virtual machines. The routing namespace can apply an MTU, an 802.1Q tag on each arm, and NAT, and it records pcapng captures on either arm.

```bash
sudo tests/harness/netns.sh up                       # FPS_MTU, FPS_NAT, FPS_CLIENT_VLAN, and more configure it
sudo tests/harness/netns.sh capture start out.pcapng client
sudo tests/harness/netns.sh exec client curl "http://$(tests/harness/netns.sh info | sed -n 's/^SERVER_ADDR=//p'):8080/"
sudo tests/harness/netns.sh capture stop
sudo tests/harness/netns.sh down                     # removes every namespace, link, and route
```

A test reads addresses from `netns.sh info` and sets `FPS_NETNS` to a name of its own, so several harnesses run side by side. The harness turns off IPv6 and the veth segmentation offloads by default, so captures hold only test traffic in frames no larger than the MTU. The [harness README](https://github.com/alrawi/FixingPointSystem/blob/main/tests/harness/README.md) lists every command and setting. The `harness` job of `.github/workflows/qa-harness.yml` runs the self test as root on `ubuntu-24.04`, including the VLAN case that needs the `8021q` kernel module.

A user space receiver in the harness must not verify the UDP checksum of a frame that the kernel sent over a veth pair. The harness leaves transmit checksum offload on, so the field holds only the partial checksum of the pseudo header (HST-04).

## Gate suites

Each gate suite lives under `tests/gates/gate<N>/` and has one entry point, `run.sh`, which writes `report.md` with measured values and a pass or fail verdict per criterion. A gate suite uses only public interfaces, which are the REST API, the agent binary, the harness, and the realism runner. The owner signs off a gate after reading its report.

The Gate 1 suite of QA-04 runs with `make build-qa-gate1` and then `sudo make e2e-qa-gate1`, and it writes `summary.json` next to `report.md`. The Gate 2 suite of QA-05 lives in `tests/gates/gate2/`. It runs with `make build-qa-gate2`, then `sudo make e2e-qa-gate2` and `make e2e-qa-gate2-image`, and the `qa-gate2` workflow runs it; the Gate 2 section of [Gates](Gates.md) describes it. The `qa-gate1` workflow runs the Gate 1 suite, and [Gates](Gates.md) describes its design.

A test that waits for an agent state must also wait for the events of that state, because the agent manager delivers events after it updates the state (CTL-23).
