# Contributing

We build FixingPointSystem with a swarm of AI coding agents under human review (decision D9). The rules below apply to agents and human contributors alike.

## Build from source

This builds the agent, the controller, and the command line tool from a checkout, and runs a first test with one agent over loopback. It needs an x86_64 Linux host with kernel 6.3 or newer, [rustup](https://rustup.rs) (it installs the compiler that `rust-toolchain.toml` names), a C compiler and `make`, Go 1.24 or newer, `curl`, and `openssl`. Ports 8443 to 8445 and 8080 must be free. It needs no root. Run the commands in one shell, from the root of the checkout.

```bash
# 1. Build the agent, the controller, and the command line tool.
cargo build --release --locked -p fps-agent
mkdir -p target/quickstart
GOWORK=off go build -C controller -o ../target/quickstart/fps-controller ./cmd/fps-controller
GOWORK=off go build -C cli -o ../target/quickstart/fps ./cmd/fps
cp "${CARGO_TARGET_DIR:-target}/release/fps-agent" target/quickstart/

# 2. Start the controller with one random token.
cd target/quickstart
export FPS_TOKEN=$(openssl rand -hex 16)
cat > controller.yaml <<YAML
data_dir: data
tokens:
  - { name: admin, scope: admin, token: $FPS_TOKEN }
YAML
./fps-controller -config controller.yaml 2> controller.log &
sleep 2

# 3. Install the http1 module.
tar -czf http1.tar.gz -C ../../modules/http1 $(ls ../../modules/http1)
curl -sS --fail-with-body -H "Authorization: Bearer $FPS_TOKEN" -H 'Content-Type: application/gzip' \
  --data-binary @http1.tar.gz http://localhost:8443/v1/modules; echo

# 4. Enroll and start one agent.
(umask 077; ./fps-controller token -config controller.yaml -agent-id agent-1 > agent.token)
./fps-agent connect --controller https://localhost:8444 --agent-id agent-1 --modules ../../modules \
  --backend kernel --cert-dir agent-pki --tls-ca data/pki/ca.crt --enroll-token-file agent.token 2> agent.log &
sleep 3

# 5. Run a first test over loopback: 100 HTTP fetches a second for 20 seconds.
export FPS_URL=http://localhost:8443
iface=$(./fps-agent capabilities | awk '$1 == "port" { print $2; exit }')
cat > first-test.yaml <<YAML
apiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata: { name: first_run }
topology: app_sim
network:
  ports:
    - { name: client0, location: agent-1/$iface }
    - { name: server0, location: agent-1/$iface }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: 127.91.0.0/24, count: 16 }
    - { name: servers, port: server0, role: server, ipv4: 127.92.0.0/24, count: 1 }
profile:
  basis: sessions
  mix:
    - { scenario: http1/single_fetch, weight: 1 }
load:
  objective: { type: sessions_per_second, value: 100 }
  phases:
    - { name: steady, duration_s: 20, shape: hold }
timeline: { seed: 7 }
criteria:
  - { metric: sessions.failed_ratio, op: "==", value: 0 }
YAML
config=$(./fps config upload first-test.yaml)
./fps run start "$config" --agent agent-1 --watch

# 6. Look at the report, then stop the agent and the controller.
run=$(./fps run list | awk 'NR == 2 { print $1 }')
./fps report "$run" --format html > report.html
kill %2 %1
```

The last command of step 5 follows the run and prints its totals and `Verdict:  passed`. `target/quickstart/report.html` is the report. For the web UI at `http://localhost:8443/`, install Node.js 22.22 or newer and run `controller/build-ui.sh` before you build the controller in step 1.

To use a release and not a build of your own, see the [README](README.md).

## Contracts first

The files under `contracts/` define the interfaces between workstreams. A pull request that changes a contract must:

1. Change only contract files, examples, and the validator in that pull request.
2. Pass `python3 tools/contracts/validate.py` and `python3 -m pytest tools/contracts`.
3. Bump the contract version in the changed file and record the change in a new file `contracts/changes/<ID>.md`.
4. Receive approval before merge, from the repository owner or, for an additive change, from the vetting agent under decision D13 (`docs/decisions/0013-autonomous-coordination.md`).

Implementation pull requests must not edit contract files.

## One workstream per change

Each pull request touches one workstream directory, such as `spikes/s1-engine/` or a single module directory. Cross cutting changes start as an issue.

## Gates

Each phase ends at a gate with an automated acceptance suite. The owner signs off each gate, and decision D13 lets the vetting agent sign off a gate whose suite passes in CI with no waiver and unchanged criteria, except Gate 3. See `docs/phase0/README.md` for Gate 0.

## Licensing

The core is licensed under GPL-3.0. Every new dependency of the agent or controller, and every module, must carry a license compatible with GPL-3.0. `cargo deny check licenses` enforces the Rust side through `deny.toml`. Tools with incompatible licenses may run only as separate processes.

## Content provenance

Module content must be synthetic or carry a documented license. Never commit packet captures that contain personal data, credentials, or third party content without a license.

## Commit messages

Use the imperative mood in the subject line and keep it under 72 characters. Reference the decision or gate the change serves when one applies.
