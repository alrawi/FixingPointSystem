# FixingPointSystem

FixingPointSystem is an open source, modular generator of realistic application traffic for testing firewalls, intrusion prevention systems, proxies, NAT devices, and load balancers. A controller compiles test configurations, agents execute them over real TCP, UDP, and TLS sessions, and every application protocol ships as an independent, versioned module.

> **Status: version 1.3.0.** The [release notes](docs/release/v1.3.0.md) say what is new and list the known limits.

## Start in two minutes

You need a computer with x86_64 Linux and kernel 6.3 or newer, for example Ubuntu 24.04. This downloads one file (a browser does it too), starts the program without root, and runs a first test inside your computer:

```bash
wget -O fixingpoint-linux-x86_64.tar.gz https://github.com/alrawi/FixingPointSystem/releases/latest/download/fixingpoint-linux-x86_64.tar.gz
tar -xzf fixingpoint-linux-x86_64.tar.gz
cd fixingpoint
./fps up
./fps demo
```

`./fps demo` runs for 10 seconds, prints `Verdict:  passed`, and writes `report.html`, which you open in a browser. `./fps up` prints the address of the web UI, `./fps token` its password, and `./fps down` stops everything.

| You want to | Read |
|---|---|
| Go through the installation step by step, with pictures | [Install guide](https://github.com/alrawi/FixingPointSystem/wiki/Install-Guide) |
| Test a firewall between two computers | [Test a firewall with two computers](https://github.com/alrawi/FixingPointSystem/wiki/Two-Machines) |
| Keep it on a computer, so that it starts after a restart | `sudo ./fps setup --operator "$USER"`, and [the permanent install](https://github.com/alrawi/FixingPointSystem/wiki/CLI#the-permanent-install) |
| Write a module for a protocol of your own | `./fps module guide`, or [`modules/AGENTS.md`](modules/AGENTS.md) |
| Use it from scripts or CI | [The command line tool](https://github.com/alrawi/FixingPointSystem/wiki/CLI) and [the Python SDK](https://github.com/alrawi/FixingPointSystem/wiki/SDK) |
| Build it from source | [Contributing](CONTRIBUTING.md#build-from-source) |

## What it holds

| Part | What it is |
|---|---|
| Application modules | 17: `dns`, `ftp`, `hls`, `http1`, `http2`, `imap`, `ldap`, `mqtt`, `ntp`, `pop3`, `sap`, `sip_rtp`, `smb2`, `smtp`, `ssh`, `telnet`, and `web`. `http1` and `http2` also speak HTTPS, and `web` visits many sites with a DNS lookup of each. The `content` module generates message bodies and attachments for them |
| Controller | `fps-controller`, with the web UI and the REST API |
| Command line tool | `fps` |
| Python SDK | The package `fixingpoint` |
| Agent | `fps-agent`, a static binary with a kernel socket backend and an AF_XDP backend |
| Images | A virtual machine image and container images, both built from this repository |

On 2027-01-01 the agent of 1.3.0 [held](bench/qa06/results/2027-01-01-fps-qa06-v1.3.0/README.md) 100,000 new sessions a second and 2,000,000 concurrent sessions, and moved about 17.8 Gbit/s (both directions added), with one AF_XDP agent that ran both sides on a KVM guest with 16 vCPUs and two 10G ports. The [run of record of 1.0](tests/gates/gate3/results/2026-12-23-fps-qa06-shipped-build/README.md), with the same figures and longer runs, says what was and was not covered.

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
