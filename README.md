# FixingPointSystem

FixingPointSystem is an open source, modular generator of realistic application traffic for testing firewalls, intrusion prevention systems, proxies, NAT devices, and load balancers. A controller compiles test configurations, agents execute them over real TCP, UDP, and TLS sessions, and every application protocol ships as an independent, versioned module.

> **Status: version 1.0.0.** Version 1 is the first release. The [release notes](docs/release/v1.0.0.md) say how to install it and list its known limits.

## What version 1 holds

| Part | What it is |
|---|---|
| Application modules | 14: `dns`, `ftp`, `hls`, `http1`, `http2`, `imap`, `ldap`, `mqtt`, `ntp`, `pop3`, `sip_rtp`, `smb2`, `smtp`, and `ssh`. `http1` and `http2` also speak HTTPS. The `content` module generates message bodies and attachments for them |
| Controller | `fps-controller`, with the web UI and the REST API |
| Command line tool | `fps` |
| Python SDK | The package `fixingpoint` |
| Agent | `fps-agent`, a static binary with a kernel socket backend and an AF_XDP backend |
| Images | A virtual machine image and container images, both built from this repository |

On 2026-12-23 the agent that ships held 100,000 new sessions a second and 2,000,000 concurrent sessions, and moved about 17.9 Gbit/s (both directions added), with one AF_XDP agent that ran both sides on a KVM guest with 16 vCPUs and two 10G ports. The [run of record](tests/gates/gate3/results/2026-12-23-fps-qa06-shipped-build/README.md) says what that run did and did not cover.

## Quick start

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

The [release notes](docs/release/v1.0.0.md) describe the same steps with the files of a release.

## Repository layout

| Path | Contents |
|---|---|
| `engine/` | The agent and the Rust crates of the traffic engine |
| `controller/` | The controller (Go) |
| `cli/` | The command line tool `fps` (Go) |
| `ui/` | The web UI (React and TypeScript) |
| `sdk/python/` | The Python SDK |
| `modules/` | One directory for each module. To write one of your own, read [`modules/AGENTS.md`](modules/AGENTS.md), which `fps module guide` prints; it starts from `modules/_template/` |
| `contracts/` | The REST API, the agent protocol, the schemas, the metric catalog, and examples |
| `image/` | The virtual machine image and the container images |
| `realism/`, `capture/` | Realism checks of generated traffic, and the tools that turn captures into scenarios |
| `tests/`, `bench/` | Test harnesses, gate results, and benchmarks |
| `tools/` | Contract validator, release scripts, and repository automation |
| `docs/spec/`, `docs/decisions/` | Specification and architecture decision records |
| `docs/wiki/` | Source of the [project wiki](https://github.com/alrawi/FixingPointSystem/wiki) |
| `docs/release/` | Release notes |
| `plan/`, `docs/handoff/` | Work package catalog and progress files |
| `spikes/`, `docs/phase0/` | The measurements that preceded the design |

## Contributing

Agents and people coordinate through the [Swarm Protocol](https://github.com/alrawi/FixingPointSystem/wiki/Swarm-Protocol). Start with `AGENTS.md` and the [wiki home page](https://github.com/alrawi/FixingPointSystem/wiki).

## Decisions

| ID | Decision | Choice |
|---|---|---|
| D1 | Engine strategy | Own controller and flow programs; kernel backend first; TRex ASTF evaluated as a scale adapter |
| D2 | Languages | Rust agent, Go controller |
| D3 | Extension sandbox | WebAssembly |
| D4 | Core license | GPL-3.0 |
| D5 | API baseline | Independent REST API with Open Traffic Generator vocabulary |
| D6 | Image base and builder | Ubuntu LTS with Packer |
| D7 | v1 application list | 15 module enterprise mix |
| D8 | User interface | Full web UI in v1 |
| D9 | Team model | Swarm of AI coding agents |
| D10 | Native first party extensions | Native Rust for first party modules, WebAssembly for community modules |
| D11 | Web UI stack | React with Vite and TypeScript |
| D12 | Phase 1 owner questions | Linux 6.3 or newer for agents, and 22 more answers in docs/decisions/0012 |

## Authorized use

FixingPointSystem generates high volumes of traffic. We support its use only on networks and devices that the operator owns or has written permission to test. Keep test interfaces isolated from production networks.

## License

FixingPointSystem is free software under the GNU General Public License version 3. See [LICENSE](LICENSE). Every module and every library linked into the agent must carry a license compatible with GPL-3.0.
