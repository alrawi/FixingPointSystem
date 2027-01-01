# Agent

This page describes the agent of the AGT workstream. The crate [`fps-agent`](https://github.com/alrawi/FixingPointSystem/tree/main/engine/fps-agent) holds the agent binary. AGT-03 added capability detection, which [Implementation Plan](Implementation-Plan.md) describes, and AGT-01 adds the standalone mode, which runs a plan without a controller. AGT-02 added the client loop that dials the controller, which the section [Controller session](#controller-session) describes, and AGT-06 added the kernel requirement and the redial policy, which the sections [Kernel requirement](#kernel-requirement) and [Redial policy](#redial-policy) describe. AGT-05 added the handlers of the v0.2 commands `UpdateRates`, `StartCapture`, and `StopCapture`, which the section [Run time rates and captures](#run-time-rates-and-captures) describes. AGT-08 added mutual TLS, enrollment, and renewal, which the section [Mutual TLS and enrollment](#mutual-tls-and-enrollment) describes. AGT-07 applies module settings and reports every session series with the `side` label, which the sections [Module settings](#module-settings), [Snapshot lines](#snapshot-lines), and [Criteria](#criteria) describe. AGT-09 serves the capture download of CON-13, which the section [Capture download](#capture-download) describes. AGT-04 verifies module signatures against a trust store, which the section [Signed modules](#signed-modules) describes. AGT-10 shares one capture cell between the TCP and UDP workers and checks a pinned fingerprint during the enrollment handshake, which the sections [Run time rates and captures](#run-time-rates-and-captures) and [Trust](#trust) describe, and it classifies a close right after the handshake, which the section [Permanent failures](#permanent-failures) describes. AGT-11 loads the WebAssembly extension of a module and wraps the UDP session functions with it, which the section [WebAssembly extensions](#webassembly-extensions) describes. AGT-14 builds the TLS profiles of a run, ships the TLS key log in the capture file, and applies the labels of a criterion, which the sections [TLS profiles](#tls-profiles) and [Criteria](#criteria) describe. AGT-22 selects the transport backend at boot and reports it, with the kernel release and the XDP mode of the ports, which the section [Backend selection](#backend-selection) describes. AGT-24 makes a run start the selected backend, lets a forced AF_XDP run work before the flip of `TRANSPORT_AVAILABLE`, and reads the bound mode from the sockets, which the section [Starting the selected backend](#starting-the-selected-backend) describes. AGT-25 runs the workers on the datapath through the transport seam of the runtime, which the section [Workers on the datapath](#workers-on-the-datapath) describes. AGT-29 lets an agent that nobody forced to AF_XDP run a plan that the datapath refuses on the kernel backend, and reports the backend that ran and the bound mode of each port in the heartbeat, which the section [A plan that the datapath refuses](#a-plan-that-the-datapath-refuses) describes. AGT-30 starts one datapath lane per plan worker, up to the queue count of each port, which the section [Lanes](#lanes) describes. AGT-31 binds every receive queue of each port and gives the queues that no lane serves to the datapath, which the section [Receive only queues](#receive-only-queues) describes. TRN-31 set `TRANSPORT_AVAILABLE`, so an agent that nobody forced selects AF_XDP on a host with native XDP, which the section [Backend selection](#backend-selection) describes with the limits of that default.

## Standalone mode

The command below runs one plan file and exits with the verdict of its criteria.

```bash
fps-agent run --plan contracts/examples/plans/http_dns_smoke.json \
  --modules contracts/examples/modules [--side both|client|server] [--linger SECONDS] \
  [--keylog FILE] [--module-trust-store FILE] [--dev-modules]
```

`--keylog FILE` writes the TLS secrets of the run in the NSS key log format (AGT-27), so that a capture of the run, which a tool such as `tcpdump` takes outside the agent, can be decrypted (`editcap --inject-secrets tls,FILE` embeds the lines, and the realism run `engine/fps-datapath/realism/http1-afxdp.sh` does so). The agent creates the file before the run starts, with mode 0600 (it sets that mode on a file that exists, too), so a path that cannot be written ends the command with exit code 2 before any load, and it fills the file when the run ends. The same 32 MiB limit as for a capture applies, and the agent logs "(truncated)" when it cuts the lines. Without the flag a standalone run keeps no secret. A key log is as sensitive as a private key.

| Exit code | Meaning |
|---|---|
| 0 | The run completed and every criterion holds |
| 1 | The run completed and at least one criterion fails |
| 2 | A usage error, an invalid plan, a module or scenario that fails its checks, a feature that the mode does not run, a failed worker, or a kernel before Linux 6.3 |

The run takes eight steps.

1. Read the plan in the canonical JSON mapping of `fps.agent.v1.Plan` from `contracts/README.md`. The reader rejects unknown fields, reads `seed` as a string or a number, reads durations such as `"30s"`, and checks the references between modules, scenarios, mix entries, pools, and workers.
2. Load every module of the plan from `DIR/<name>`. The manifest must carry the plan's name and version (read as YAML since AGT-35, so a comment or quotes on the version line are no part of it), and the tree digest of the directory must equal the plan digest. The digest follows the rule of `contracts/README.md`, so a symbolic link fails the run.
3. Check the digest of every scenario source, compile it in the call scope of its module with `Scenario::parse_instance` of `fps-flow` (AGT-16, which also accepts `spawned` flows and the `spawn` action), apply the mix parameters as variable overrides, and fold constants. An integral JSON number binds as an integer.
4. Register the native template functions of decision D10. A module gets the functions of its crate, `fps-module-http1` or `fps-module-dns`, only when its manifest catalog equals the crate catalog in names, parameter order, types, and required parameters. The run reports every module without native functions on stderr, and calls into such a module fail the session. A module that ships `extension.wasm` is served by its extension instead, see [WebAssembly extensions](#webassembly-extensions).
5. Turn every plan worker into engine workers, as the next section describes.
6. Start the server workers, then the client workers. TCP flows run on `fps-runtime`. UDP flows run on worker threads of the agent with the datagram openers of `fps-backend-kernel`, or through the `Transport` of the datapath on the AF_XDP backend, with the same session ids, generators, and metric series as the TCP workers.
7. Write one counter snapshot per second to stdout as a JSON line, and a final line with `isFinal` when the run ends.
8. Evaluate the criteria and print the totals of each side, every criterion, and the verdict on stderr. A criterion on a rate such as `sessions.rate` is still an error in a run of the agent alone, because only the controller derives the rates.

A plan may carry `drainTimeout` (agent protocol 0.2.11, BUG-1007). The agent then resets the open client sessions that long after the load phases, in place of 30 s, and its servers wait at least 5 s longer than that for clients elsewhere, also under `--linger`.

The standalone mode runs the backend that the plan names: `BACKEND_KERNEL`, or `BACKEND_AF_XDP`, which starts the datapath and runs the workers on it, see [Starting the selected backend](#starting-the-selected-backend) and [Workers on the datapath](#workers-on-the-datapath). Other backends and external servers named by host name end the run with exit code 2. A scenario with several flows runs as a scenario instance, see [Scenarios with several flows](#scenarios-with-several-flows).

### From plan workers to engine workers

An engine worker runs one side of one flow, so one plan worker becomes several engine workers. Every rate of a plan worker gives a client worker, and every mix entry whose server pool has a host range on the plan worker gives a server worker. The engine worker id is the plan worker id shifted left by 8 bits, plus the mix index shifted left by 1 bit, plus 1 on the server side. Plans therefore hold at most 256 workers and 128 mix entries. Every engine worker pins to the core of its plan worker, and a pin that fails leaves the thread unpinned.

| Setting | Value |
|---|---|
| Client source addresses | The plan worker's range of the entry's client pool, picked round robin per session |
| Client destinations | The plan worker's range of the entry's server pool, so a session stays on its worker, or the whole slice when the worker owns no range there |
| Client schedule | The rate as `sessions_per_second` or `concurrent_sessions`, the plan phases, Poisson arrivals, and the stream of the plan worker id and mix index |
| Server listen addresses | Every address of the plan worker's range of the server pool, at the constant port of the scenario's `accept` |
| Topology | `TOPOLOGY_APP_SIM` runs both sides, `TOPOLOGY_CLIENT_SIM` sends to the IP addresses of `externalServers`, and `TOPOLOGY_SERVER_SIM` runs only servers |

Two mix entries that listen on the same transport, address, and port fail the run, because the server could not tell their sessions apart.

The agent does not configure addresses. Every pool address that a worker binds must be local to the namespace of the process, for example through a `local` route on the loopback for the whole prefix, which [Hosts](Hosts.md) calls AnyIP. Port setup with `fps-hosts` moves an interface into a namespace of its own, which needs the process to enter that namespace, and we leave that step to a later package.

### The seed of the agent

The workers of every agent count their ids from 0, so agents that share the run seed would draw the same streams and start their sessions in step (bug #875). Each agent therefore derives a seed of its own with `Plan::agent_seed` from `seed` and `agentIndex` (agent protocol 0.2.8, CON-37), and every generator of the agent uses it: schedules, host selection, session draws, `fill` bytes, DHCP clients, and capture sampling. Index 0, which an absent field also gives, leaves the seed as it is. The TLS authority of a run is the one exception and derives from `seed`, because the client and the server of a session may run on different agents. A person who writes the plan files of several agents by hand gives each file its own `agentIndex`.

### First party modules

First party modules implement their template functions in Rust (decision D10), and the agent links their crates. One registry in `modules.rs` (AGT-13) maps a module name to the function catalog of its crate and a constructor. The registry holds `http1`, `dns`, `content`, `smtp`, `imap`, `pop3`, `ftp`, `smb2` (AGT-19), `http2`, `ssh`, `sip_rtp` (AGT-20), and `ntp`, `mqtt`, `ldap`, and `hls` (AGT-21). A module whose native functions are a unit value and take no settings needs one line, `stateless!(fps_module_x, X)`, and a dependency in `Cargo.toml`. A module that reads settings, as `dns` does, or whose value holds state, as `http2` does (one HPACK encoder and decoder per connection side, copied for every session) and `ssh` does (AGT-17: the keys and packet counters of one SSH session), gets a constructor function of its own. `fps_module_ssh::Ssh` is not `Clone`, because a copy would carry the keys of one session into another, so the registry holds a wrapper whose clone is a fresh `Ssh`, and every session side starts a new key exchange from nothing. `SipRtp` (AGT-20) holds the RTP stream and the pacing clock of one flow side and is `Clone`, and the registry value itself never renders, so a clone starts from nothing. The runtime asks the factory once per flow side, so the signaling and the media flow of a call, and the client and the server end of each, get their own `SipRtp`. `NativeFunctions` copies the registered functions per session and routes each call by its module name.

`NativeFunctions::for_modules` registers a module only when the catalog of its manifest equals the catalog of its crate in names, parameter order, types, and required parameters. A module that the registry does not know, or whose manifest differs, stays without native functions and the run notes it, unless its WebAssembly extension serves it. Settings for such a module end the run, extension or not.

The plan lists the modules of its scenarios and nothing more, so an smtp plan names smtp and not `content`, whose functions the smtp scenarios call through `requires`. The registry therefore also registers every module that a plan module requires and the plan omits, when the registry knows it, with no settings. When the manifest of that module is installed in the modules directory, its catalog must equal the crate catalog, as for a listed module. The run notes `module content, which smtp requires, runs the native functions of this agent`.

The `ftp` scenarios run since AGT-16, because each has a control flow that spawns its data flows and the agent runs such scenarios as instances. The manifest of `http2` merged with MOD-06, so the unit tests of the registry now require a manifest for every registered module and keep no exception.

The agent reads each module tree once. The digest pass keeps the bytes of `manifest.yaml` and `extension.wasm` of the tree, and the agent parses and compiles those bytes (AGT-17 for the manifest, AGT-16 for the extension). A manifest that a writer swaps after the digest matched is never parsed, and one swapped during the pass either fails the digest or is the digested one, so the catalog that the agent compiles the scenarios against is the one that the plan digest and its signature name. `modules::installed`, which reports the modules to the controller, takes the name, version, and digest from one pass as well.

### Scenarios with several flows

A scenario with several flows runs as a scenario instance of `fps-runtime` (ENG-23). The agent compiles every scenario with `Scenario::parse_instance`, so a `spawned` flow and the `spawn` action load, and it assembles the workers as for a scenario with one flow: the entry flow, which is the first flow, gives the L4 protocol, the accept port, and the hosts, and the worker runs the other flows inside the instance. The server workers bind the data ports themselves, and `ExternalServer.port` of a client simulator topology replaces the port of the control connection only. `assemble::check_flows` refuses at prepare a scenario whose entry flow is `spawned`, which no client could start. Since AGT-20 it no longer refuses a scenario with a UDP flow among several, because the instance runner of the runtime opens datagram flows since ENG-26. A scenario with several flows runs on the runtime workers whatever the L4 protocol of its entry flow: with a UDP entry flow the client dials it with a datagram connector, and the server worker binds UDP sockets at the accept port and starts one instance for the first datagram of each peer. A scenario with one UDP flow runs on the UDP workers of the agent as before (`assemble::udp_worker`). The `sip_rtp` call scenarios (a UDP signaling flow that spawns a UDP media flow) run this way. A late datagram of a finished call opens a new session on the UDP entry port, which fails and ends, as in the kernel backend.

`FlowRef::port` carries the name of the test port that a side runs on, which the runtime puts in the `port` label of the `tls.*` series: a client worker uses the port of its client pool, and a server worker the port of its server pool. A pool without a port name leaves the label at `default`.

### Module settings

`ModuleRef.settings` (CON-11) holds `modules.<name>.settings` of the test configuration, which the controller validated against the settings schema of the manifest. The agent applies them when it loads the plan, in `modules::NativeFunctions::for_modules`, through the registry above. The `dns` module reads `zone_file` (MOD-19): a relative path resolves against the module directory `<modules dir>/dns`, and the server answers from that zone instead of the shipped one.

A setting path may not leave the module directory. The contract does not allow paths outside it, so the agent refuses a path with a `..` component and any path whose canonical form (symbolic links resolved) lies outside the module directory, absolute paths included. An absolute path that names a file inside the module directory works. The failure ends `prepare` with `InvalidArgument` and a message such as `module dns: settings: zone_file: "../x.zone" has a .. component, which could leave the module directory`. A missing file, a zone with a syntax error, an unknown key, and a value of the wrong type end `prepare` the same way.

The agent refuses settings that it cannot apply, and never skips them in silence, because a run that ignores them measures another test. That covers a module that has no native functions in this agent, such as a module whose manifest catalog differs from its crate, and a module whose native functions take no settings, such as `http1`. A module without settings behaves as before.

### Signed modules

AGT-04 makes the agent verify the signature of every module before it loads the module, with the check that the controller applies at install (CTL-11, CTL-28, [Controller](Controller.md#signature-checks-at-install-and-in-plans)). The code is `src/trust.rs`, and `modules::load` calls it for each module of a plan, in the standalone mode and for a `prepare` command alike.

```
fps-agent run     ... [--module-trust-store FILE] [--dev-modules]
fps-agent connect ... [--module-trust-store FILE] [--dev-modules]
```

**What is signed.** The signature of a module is an Ed25519 signature over the UTF-8 bytes of its tree digest, the `sha256:` string of rule 1 of `contracts/README.md`. The plan carries it in `ModuleRef.signature` (base64 in the canonical JSON) and `ModuleRef.signature_key_id` (CON-05). The agent computes the tree digest of the module directory with `modules::tree_digest`, which is the same rule as `registry.TreeDigest` and `signing.ArchiveDigest` of the controller, and requires it to equal the digest of the plan. The signature then covers the bytes that the agent runs. The agent never reads an archive, because the controller installs archives and the agent reads trees under `--modules`. A key id is `ed25519:` and the hex of the first 16 bytes of the SHA-256 of the public key. The signature check is Ed25519 of `ring`, which the lock already held through rustls, so the agent adds no package.

**The trust store.** `--module-trust-store FILE` names a file in the format of the controller's `trust_store_file`: `version` 1 and a list of keys with `key_id`, `public_key` (base64), `status`, and for a retired key `retired_after` (RFC 3339). The parser refuses what the Go parser refuses, which are unknown fields, trailing data, a key id that its key does not derive, a retired key without a cutoff, a cutoff on another standing, and a key twice. The agent reads the file at startup, so a malformed file ends the process with exit code 2 before it dials. A rotation that adds a key means copying the new file to the agents and restarting them. An active key verifies at any time, a retired key strictly before its cutoff, and a revoked key never. The checks run in the order of the Go verifier, so the error names the first fault: no signature, a signature that is not 64 bytes, an unknown key, a revoked key, a retired key past its cutoff, and last the signature.

| Case | Without `--dev-modules` | With `--dev-modules` |
|---|---|---|
| Valid signature of an active key, or of a retired key before its cutoff | Loads | Loads, no warning |
| No signature, a signature of the wrong length, an unknown key, a revoked key, a retired key past its cutoff, or a signature that does not verify | `prepare` fails with `ERROR_CODE_FAILED_PRECONDITION`, and `run` ends with exit code 2 | Loads, and a `warn` log line names the module and the reason |
| Tree digest differs from the plan digest, and the controller sent no manifest that fits | Fails | Fails, because the digest check of AGT-02 is not a signature check |
| No `--module-trust-store` | Loads and ignores any signature, with one warning that signatures are not required | The same |

With no trust store the agent behaves like a controller without `trust_store_file`: it requires no signature and checks none, and it logs one warning per plan (`no --module-trust-store: ...`). A signature that comes with a module cannot be checked without keys, so the agent ignores it. This default keeps the example modules and the controller end to end test working, which install unsigned modules. A fleet that wants signatures sets the flag on every agent. `--dev-modules` is for developers: with a trust store it lets a module through that fails the signature check and warns for each, and it changes nothing when there is no trust store.

The plan JSON reader of the standalone mode accepts `signature` and `signatureKeyId` on a module. It read neither before, and its strict reader refused a plan that carried them.

**Tests.** `tests/signing.rs` runs the module loader on the example modules. The golden test builds a small tree, requires the tree digest that Python computed from rule 1, and signs it with the key of seed 0x07, the key of the CTL-11 vectors, and requires the signature and key id of Python and of `golden_test.go`. The other tests cover a valid signature, a changed tree (digest error in both modes), a tree whose plan digest was rewritten (bad signature, accepted with a warning in developer mode), an unknown key, an unsigned module, a revoked key, a retired key on both sides of its cutoff with an injected clock, a plan in the canonical JSON with base64 signatures, and the default without a trust store. The unit tests of `src/trust.rs` pin the key ids and the signature of the vectors, the order of the checks, and the parser rules.

### Modules from the controller

After 1.2.0 an agent runs a module that is not in its modules directory, or is there in another version (CON-46). The `prepare` command carries the manifest of each module of the plan and the lines that the tree digest covers. The scenario sources are in the plan already, and the agent reads nothing else of a module without native functions and without an extension. `SentTree` in `modules.rs` checks the entry before anything uses it:

1. The SHA-256 of the lines is the digest of the plan, and the paths are in ascending order.
2. The SHA-256 of the manifest is the one in the line of `manifest.yaml`.
3. The name and the version of the manifest are those of the plan.
4. No line names an `extension.wasm`, and the agent has no native functions for the module.

A tree in the directory that has the digest of the plan comes first. The agent keeps what the controller sent in memory for the run, writes no file, and logs a note with the name of the module. The check of the signature is the same for both, so an agent with `--module-trust-store` refuses a sent module without a valid signature.

A module with native functions, such as `http1`, and a module with an `extension.wasm` must be in the directory. An extension is code, and the crate of a native module can read other files of the tree. An agent with `--installed-modules-only` ignores everything that the controller sends and needs every module in its directory. `Capabilities.takes_modules` and `takes_modules` of the REST API say which of the two an agent does.

### WebAssembly extensions

AGT-11 runs the `extension.wasm` of a module (ENG-11, ENG-17, [Engine](Engine.md#webassembly-extensions-in-sessions)) in the agent. `modules::load` does it for every module of a plan, in the standalone mode and for a `prepare` command alike.

**Order.** The extension is a file of the module tree, so the tree digest that must equal the plan digest, and the signature of AGT-04 over that digest, cover its bytes. `modules::load` checks the digest and the signature of a module first, and only then compiles its extension. A changed `extension.wasm` therefore fails the digest check before anything compiles it, and a module whose signature fails (without `--dev-modules`) is never compiled.

**One read (AGT-16).** The pass that digests the module tree reads `extension.wasm` once and keeps its bytes, and `ExtensionSet::load_module_bytes` compiles those bytes. The file is not read a second time, so a writer that replaces it after the digest check changes nothing that runs. Before AGT-16 the agent called `ExtensionSet::load_module_dir`, which read the file again after the digest. `tests/extensions.rs` swaps the file inside the hook of `modules::load_with`, between the digest and the compile, and the plan still loads with the digested extension. The manifest is still read by its own call before the digest pass, which the same flaw would apply to, and it could close it by parsing the manifest from the bytes that the digest pass kept.

**Cost.** A module without `extension.wasm` costs one stat call. The agent creates the WebAssembly engine at the first extension, so a plan without extensions starts none, and `LoadedModules::extensions` is `None`. With an extension, `assemble` hands one shared `Arc<ExtensionSet>` to `FlowRef::extensions` of every flow. Each session instantiates its own copy at its first call of the module, with the default `fps_wasm::Limits` (20 million fuel units per hook call, 16 MiB of memory).

**Refusal.** An extension that does not compile, or whose catalog differs from the manifest in a function name, a parameter name, order, type, or required flag, ends `prepare` with `ERROR_CODE_FAILED_PRECONDITION`, and `run` with exit code 2. The message names the module and the first difference, such as `module xmod: extension catalog differs from the manifest: the manifest has function 'fail'`. The agent does not run a plan without the extension, because it would measure another test. The run lists a module that runs an extension in its notes, in place of the note that the module has no native functions. If a module has native functions and an extension, the extension serves its calls.

**Sessions.** The TCP workers use the wrapper of `fps-runtime`. The UDP workers of the agent build it the same way in `udp.rs`: `ExtensionSet::session_functions` wraps the native functions with a `SessionKey` of the run seed, the global session id, the side, the scenario, and the flow, and `finish` ends the extension sessions with the `on-close` hook after the outcome is recorded, with the `CloseReason` that the outcome maps to. A looping, trapping, or failing extension ends only its own session with the failure reason `extension_error`, and other sessions on the same thread and the same compiled component go on. A flow without an extension set takes no wrapper.

**Limits of the first version.** The interpreter has no seam for `send`, timers, or `on-data` (ENG-17), so an extension serves template functions (`render`) and `on-close` only. A UDP session reports the transport `tcp` to `on-open`, because `SessionExtensions` fixes it. The limits are the defaults, and no plan setting changes them.

### Snapshot lines

Each line is the proto3 JSON mapping of an aggregate `CounterSnapshot` with `planId`, `sequence` from 1, `time`, the `phase` at that moment, and the counters, gauges, and histograms of every side that the process runs. Catalog 0.2.0 gives every scenario and transport series the `side` label, so the client series and the server series of one session sit side by side in the line and do not add up. The UDP workers of the agent register their series through `fps_stats::SessionCounters`, as the TCP workers of `fps-runtime` do, so both transports label their series alike. A process that runs one side only, as with `--side client`, carries that side. A sum over every label of one line counts each session of a two sided process twice, so a reader selects `side` first. The counters are cumulative from the start of the run.

### Sides and the end of a run

The sides of a process follow from its plan: a client for every rate of a worker, and a server for every host range of a server pool. `--side client` and `--side server` stay for running the two sides of one plan in two network namespaces. A `--side` that leaves the plan nothing to run, such as `--side client` on a plan without a rate, is refused with a text that says that it contradicts the plan. A process with client workers ends when every schedule ends and every session closes, and it resets client sessions that are still open 30 seconds after the load phases. A process with server workers only stops them when the load phases end plus the linger time, five seconds by default. Server workers then let open sessions finish within two seconds.

### Clients and servers on different agents

A test with the clients on one machine and the servers on another gives each agent the plan of its side (CON-41, AGT-39), as [Controller](Controller.md#clients-and-servers-on-different-agents) describes. Neither agent needs `--side`.

**The agent of the clients** holds the server pool as a slice of `count` 0. It starts no server for it, and its workers dial the whole pool, the indices 0 to `poolCount` - 1, with the same choice of a destination per session as over a slice. Its open file limit counts one descriptor per session.

**The agent of the servers** has no rate (`Plan::serves_only`). Its plan holds the client pool as a slice of `count` 0 (agent protocol 0.2.10, bug #1006), which gives it no address and no session and is only there for [the check of the host](#the-check-of-the-host). No mix entry names it, and `Plan::pool` never reads an empty `clientPool` as such a slice. Under a controller it listens from the start command to the stop command, which arrives after the clients drained. Without one it ends the run by itself 35 seconds after the load phases, as stopped and not as failed. That covers the 30 seconds that a client leaves a session open and the half start lead by which the server starts earlier. The plan does not say how many sessions will arrive, so the agent raises its soft open file limit to the hard limit. `fps-agent run` has no stop command, and `--linger` keeps its meaning there: set it above the longest session that is still open when the load ends, such as `--linger 35`. A `TOPOLOGY_SERVER_SIM` plan is not such a plan and keeps the linger time.

**The agent of both sides** (`Plan::serves_remote`) has a rate and also a mix entry only for its servers: the entry has no client pool, and no worker has a rate for it. Two agents that each dial the other have such plans. The agent cannot count the sessions that are still to come, so after its own clients have finished it stays until the first of three: the stop command, the load phases are over and its servers have had no open session for the linger time (five seconds by default), or 35 seconds after the load phases. It reads `sessions.concurrent` and `sessions.attempted` of the server side every 200 ms. The controller sends no stop to such agents while both have the role `both`, and completes the run when both have ended, about five seconds after the last session in the normal case. A run in one direction and every plan of v1.0.0 keep their behaviour.

**Backend.** AF_XDP holds both sides of a session in one process, so it refuses both plans with a text that names the cause and the kernel backend. An agent that nobody forced falls back at `prepare` and reports the kernel backend.

**What the hosts need.** Each agent binds the addresses of its own pool, and the path between them routes each pool to its machine. `tests/netns_split.sh` shows the commands (`ip route add local <pool> dev lo`).

### The check of the host

The kernel backend uses the addresses and routes of the host, and the agent changes neither. Before a run starts, at `prepare` and in `fps-agent run`, it looks at what the plan needs (`fps_agent::hostcheck`, AGT-40). A fault fails `prepare` with `FAILED_PRECONDITION` and ends `fps-agent run` with exit code 2. The AF_XDP backend has addresses of its own and is not checked. An agent that falls back to the kernel backend is.

| What is looked at | Fault | Command in the message |
|---|---|---|
| The first and last address of each pool that this process serves or dials from | Not local | `sudo ip route add local <prefix> dev lo` |
| The same, for an IPv6 pool | A socket cannot bind it | also `sudo sysctl -w net.ipv6.ip_nonlocal_bind=1` |
| The route to the first and last address of a pool on another agent, from an address of the own pool | No route | `sudo ip route add <prefix> via <address of the device under test> dev <interface>` |
| | The route leaves through another interface than the one of the plan port. The traffic would pass by the device under test, and nearly every computer has a default route that leads there | the same with `replace` |
| | The addresses are local here, so the test would not leave the machine | `sudo ip route del local <prefix> dev lo` |
| The way back, to the first and last address of a client pool on another agent, from an address of each own server pool on the port that the slice names | The route leaves through another interface than the one of that port, or the client addresses are local here. A missing route is no fault: it cannot give a false pass | as above, `replace` or `del local` |
| The interface of the plan port, for a pool on another agent | The host has no interface of that name | none |

The answer has two lines, however many faults there are: the causes, and `run:` with the commands joined by `&&`. A route back through another interface adds a sentence about address translation, see below.

```
host pool clients (198.18.1.0/24) of port client0 on veth-c0 is not on this host; no route to host pool servers (198.19.1.0/24) on another agent, which port client0 on veth-c0 has to reach
run: sudo ip route add local 198.18.1.0/24 dev lo && sudo ip route add 198.19.1.0/24 via <address of the device under test> dev veth-c0
```

- **Local means local in the routing table.** A bind alone is not enough, because `net.ipv4.ip_nonlocal_bind=1` lets it pass for an address that nothing answers. The table is asked over rtnetlink, which costs as much as a bind. A transparent proxy setup that makes addresses local only for marked packets is reported as not local.
- **Stacked interfaces.** A route through a VLAN, macvlan, or ipvlan interface on the port, or through a bond or bridge that holds it, counts as the port. A route through the untagged interface does not count when the plan port is the VLAN.
- **Loopback.** 127.0.0.0/8 and ::1 are local anyway. A pool on another agent in that range is not looked up, so agents that share one host still run.
- **The way back (bug #1006).** A test has its clients on one computer and its servers on another, and the second computer has a default route through its management network. Without a route to the clients through the device under test, every answer leaves through that network, and the run passes although half of the traffic never crosses the device. The agent of the servers therefore fails `prepare`:

  ```
  the route to host pool clients (198.18.1.0/24) goes through mgmt0 and not through veth-s0 of port server0, so the answers would pass by the device under test
  run: sudo ip route replace 198.18.1.0/24 via <address of the device under test> dev veth-s0
  If the device under test translates the addresses of the clients, the route to 198.18.1.0/24 is not used, and adding it does no harm.
  ```

  The third line follows the `run:` line only for this fault. A test that is asymmetric on purpose is refused too. The plan of the compiler holds no client pool when the servers that the pool dials sit on several ports of the agent, so that case is not checked.
- The work does not grow with the number of hosts. A look up that the host does not answer is not a fault. External servers of a client simulation are not looked up.

### Response time and transactions

The agent records `transactions.attempted`, `transactions.succeeded`, and `sessions.response_time` on the client side of every TCP and UDP scenario (BUG-1036). The rule for users is: the clock starts when a client sends a request and stops when it has the whole answer. The client's own pauses do not count.

A transaction is one send, or several sends with no expect between them, and every expect that reads the answer. It needs nothing in the scenario.

| In the client's flow | Effect |
|---|---|
| The first `send` while none is open | The clock starts, after the template is rendered and before the write |
| The end of a successful `expect` or `expect_datagram` | The clock stops here unless another expect follows. The time is the last stop minus the start |
| A `send` after an expect | The open transaction ends, and a new one starts |
| `delay` above 0, `tls_upgrade`, `close` with `fin` or `rst`, the end of the program | The open transaction ends. Without an expect it is dropped: nothing is counted |
| `loop`, `branch`, `set`, `spawn`, `close: half` | No boundary |
| An `expect` with no transaction open, such as a greeting or a push after a pause | Counted nowhere |
| A failed `send` or `expect`, a timeout included | `attempted` only, with no time |
| A failed `send` that would start a new transaction | The one before it counts as succeeded, the new one as attempted |
| Another failure (`set`, a template, TLS) | Succeeded when an expect already ended, otherwise dropped |
| A session that the engine aborts, also because a sibling flow failed | Counted nowhere |

Each flow of a scenario has its own transaction, and the series carry the application of the scenario. A transaction is counted when it ends, so a long session is counted while it runs.

Percentiles cover answered requests only, and each is timed from its own send. A stalled device delays or times out later requests without raising these numbers, so read them together with the answered share, `transactions.succeeded` of `transactions.attempted`. A scenario that sends many requests in one session counts many more transactions than one that sends one, so on a mix a pass rule names the application with `where: {application: http1}`.

The standalone agent judges pass rules on these metrics over the client side, from the end of the warmup. An agent that runs servers only does not judge them. `tests/netns_response_time.sh` measures a known delay between two machines of the harness (root, `sch_netem`, about a minute; CI does not run it).

### Criteria

A criterion has a metric, an operator, a threshold, and since AGT-14 `labels`, which select the series that it counts, as the `where` field of a test criterion does (CON-15 added the field to the wire criterion, and the controller copies `where` into it). A series counts when it carries every label of the filter with that value. Each key must be a label that the metric catalog lists for the metric, so a filter on `port` for `sessions.succeeded`, or a `side` that is neither `client` nor `server`, ends the run with a rule error that names the criterion. A histogram statistic such as `sessions.duration.p99` takes the labels of its histogram, and a derived ratio applies the filter to both of its counters.

The `side` label picks the side of the process. Without it a criterion counts the client side, as CON-08 asks, because a total over both sides counts each session twice, and a process that runs no client workers counts the server side. The exception is the plan of an agent with servers only of a test on two agents: it judges no criterion that counts the client side (a metric with the `side` label and no `side: server`), logs each as not evaluated, and leaves it to the agent of the clients. A metric without the `side` label counts as it is. The other labels (`application`, `scenario`, `reason`) aggregate when a criterion does not name them. Counters and histogram statistics count from the end of the warmup, which the agent marks with a baseline snapshot at the first tick after `warmup`, and the baseline subtracts per filter. Gauges take their final value. The derived ratios `sessions.failed_ratio` and `tls.resumption_ratio` divide their counters as the catalog formula says. A ratio over zero sessions is undefined and fails its criterion. A histogram reference needs one statistic. A gauge or histogram that the agent does not record ends the run with exit code 2. Before AGT-14 the agent refused a plan with a labeled criterion, because a silent skip would measure another rule, and the refusal is gone.

In the controller mode the controller decides the verdict from the snapshots, so the agent only needs to accept the plan. The plan JSON reader of the standalone mode takes `labels` on a criterion as a string map.

### TLS profiles

A scenario upgrades a connection with `tls_upgrade`, which names a profile (ENG-20). Since AGT-14 the agent builds the profiles that the scenarios of the mix name, sets `RuntimeConfig::tls` on every TCP worker, and sends the secrets of every handshake to a key tap. The module `fps_agent::tls` holds the code. `run::prepare` scans the compiled scenarios of the mix, both sides of every flow, and refuses the plan when an action names a profile that the table of its role lacks (`InvalidArgument` with the scenario, the role, the name, and the names that exist). A plan without `tls_upgrade` builds nothing.

| Role | Profile names | What they are |
|---|---|---|
| client | `chrome-136`, `firefox-139`, `safari-18.5`, `edge-134` | The browser profiles of the TLS module (TRN-05), with the JA4 that `modules/tls` documents |
| client | `mail-client` | The ClientHello of `firefox-139` without the ALPN extension, as Thunderbird sends it on the mail ports (AGT-16; its JA4 is not compared with a real Thunderbird) |
| server | `server-tls13`, `server-tls12` | One version each, the ALPN id `http/1.1`, a certificate for `www.example.test`, `localhost`, and every server name that an action of the plan sends, with stateless tickets |
| server | `server-tls13-h2` | TLS 1.3, selects `h2`, and `http/1.1` for a client that offers only that, with the same certificate |
| server | `server-tls13-noalpn` | TLS 1.3, selects no ALPN id, with the same certificate |

`modules/http1/tests/common/tls.rs` is the reference registry, and the agent follows it. The server name of a client action that names none is `localhost`, which `fps-runtime` fixes, and the certificate carries it. The names are DNS names. The profile tables are small on purpose: a package that needs another profile adds it to the registry of the TLS module (`fps_module_tls::browser` or `fps_module_tls::mail`) and to the name lists of `tls::client_profiles` and `tls::server_profiles`. Since AGT-17 `mail-client`, `server-tls13-h2`, and `server-tls13-noalpn` are lookups of the TLS module registry (`mail::mail_client` and `mail::server_profile`) through `tls::client_profile` and `tls::server_profile`, and the agent keeps no copy; only `server-tls13` and `server-tls12`, which the module does not register, are defined in the agent. The module's server profiles disable resumption, because a connector that several sessions share must not resume. The agent builds one connector per session, so `tls::server_profile` sets the resumption of every server profile back to stateless tickets, as the agent always had. A unit test compares every field of the three profiles with the module's.

**Trust between agents.** The client and the server side of a run are often different agents, and the only channel between them is the plan, so no agent can hand its certificate to the other. Both derive the authority of the run from the run seed: the P-256 key of the authority is the SHA-256 of a fixed label and the seed, reduced to a valid scalar, and its public point is computed with `num-bigint` (`tls::authority`). `RunAuthority::from_pkcs8_der` (added to the TLS module by AGT-14) builds the authority from that key. The server side issues its leaf certificate from its authority, and the client side trusts its own authority built the same way. The two self signed certificates differ in the bytes of the ECDSA signature, but they share the subject and the key, which is all that a trust anchor needs, and `tests/tls.rs` runs a client process and a server process, and two registries in memory, to show it. A registry built from another seed refuses the handshake. The key is a function of the seed, so anyone who knows the seed (the plan carries it) can sign a certificate that the clients of the run accept. The roots exist only inside the connectors of the engine, never in a system store, and the traffic is synthetic, so the agent accepts this. A run that must resist an attacker on the lab network needs a plan that carries a certificate, which is a contract change.

**One connector per session.** MOD-04 found that a connector with a resumption store changes its JA4 from the second handshake on, because the ClientHello then carries `pre_shared_key`. Since AGT-16 the agent registers every client profile with `TlsProfiles::with_client_factory` (ENG-24), so each session builds its own connector with an empty store, never resumes, and sends the ClientHello of its profile against any server. The server profiles issue tickets again (the default of `ServerProfile`), because nothing resumes. `tls::build` makes one connector per profile first, so a profile that cannot be built still refuses the plan at prepare. Before AGT-16 the registry shared one connector and the server profiles issued no tickets to keep it from resuming, which a third party server that issues tickets would have defeated. `tests/tls.rs` sends three handshakes through one registry against a server that issues tickets and compares the extension sets of the ClientHellos.

**The key log in the capture.** The profiles write their secrets to a `KeyTap`. The tap keeps lines only while a capture that was started with `export_tls_keys` runs, so a run without such a capture holds no secret in memory, and it keeps at most 32 MiB of lines (the agent logs a warning when it cuts them). When that capture ends, the agent joins the ring files and puts one decryption secrets block of pcapng (type `0x0A`, secrets type `TLSK`) right after the interface description of every section, so the lines stand ahead of every packet and the capture file decrypts alone in Wireshark and tshark with no key log beside it. The controller stores one file per agent and the download carries one file, so the embedded block is the least invasive choice. It needs no sidecar, no change to the download protocol, and no change in the controller. The lines of the plan go into every section, which repeats them when a long capture has several ring files. With `export_tls_keys` false the file holds no key at all. The contract lets an agent decide on its own in that case, and the agent chooses to withhold the secrets, because a capture is shared more widely than a run. The capture holds the encrypted records, since the tap sits below the TLS layer, so the lines are the only way to read the session. A key log is as sensitive as a private key, and the capture directory has mode 0700.

`tests/tls.rs` decrypts the captured https sessions with the lines of the file alone, using a decrypter that is built on `ring` and shares no code with the TLS module, checks that the lines stand ahead of the first packet and that wrong digits decrypt nothing, and checks that a capture without `export_tls_keys` has no secrets block. No tshark is needed. The controller e2e job of CI installs no tshark either.

**Limits.** The runtime records the `tls.*` series since ENG-24, so `tls.resumption_ratio` has its inputs, with the `port` label that `FlowRef::port` carries. A capture through the REST API of the controller works since AGT-12, and `tests/controller_e2e.sh` downloads one with the TLS key log in it. UDP flows with `tls_upgrade` are refused by the flow loader (ENG-22).

## Module check

`fps-agent module check` tells the author of a module what a run would refuse, and what a run would accept and still get wrong, with no controller, plan, or Python (AGT-35).

```bash
fps-agent module check DIR [--modules DIR] [--json]
fps-agent module check --rules [--json]
```

A required module is read from `<modules>/<name>`, and `--modules` defaults to the directory that holds `DIR`. The command reads the tree, parses the manifest, loads the WebAssembly extension, registers the native functions, compiles every scenario that the manifest lists, applies the variables, and checks the flows, the server port, and the TLS profiles. It does these with the functions that a run uses (`modules.rs`, `assemble.rs`, `tls.rs`), so a change of the loader changes the check with it. It differs from a run in two points. It needs no plan, so it checks no digest and no signature. It also checks the calls into a required module against that module's manifest, which a run does only when its plan lists the module. It starts no process and opens no socket.

| Rule | Level | What it finds |
|---|---|---|
| `load-error` | error | Anything that the loader of a run refuses, and a listed scenario name that two files share |
| `contract-schema` | error | A value, a key, or a type that the schemas of the contract refuse in the manifest or a scenario, such as a number in `set` (bug 1063). `schema.rs` reads the two schemas that the controller uses. A YAML merge key (`<<`) is a finding, because the loader of a run does not merge. A file with a `load-error` gets no finding of this rule |
| `missing-module` | error | A module of `requires` that is not under `--modules` |
| `missing-scenario-file` | error | A file of `scenarios` that does not exist |
| `pattern-placeholder` | error | `{{ }}` in `expect.pattern`, which is literal text |
| `unknown-parameter` | error | A property of `parameters` that names no `vars` entry of any scenario |
| `function-not-run` | error | A call of a module function that neither the agent nor the `extension.wasm` of the module serves |
| `other-side-variable` | warning | A side that reads a variable which only the `set` actions of the other side bind |
| `missing-expected-bytes` | warning | A scenario without an entry in `expected_bytes` |
| `default-not-used` | warning | A `default` of a parameter that is the value under `vars` of no scenario (AGT-41). A run uses the value under `vars` |
| `literal-backslash` | warning | A `send` or an `expect.pattern` with a backslash before `r` or `n`, which single quotes in YAML leave as two characters (AGT-41). The string literals inside `{{ }}` have escapes of their own and are not looked at |

The rules live in `check.rs` only, and `--rules --json` prints them with their sentence and advice, so a guide can be compared with the program. A finding names the file, the flow, the side, the action, and the line. In the JSON report `action` counts from 0, as `pointer` does, and the text for people counts from 1. The exit code is 0 for a clean module or for warnings, 1 for an error, and 2 for a wrong command line.

The check does not run the module, and the last line of a check without errors names the command that does, [Module test](#module-test). The check finds no wrong length, no reply that the peer does not expect, and no wrong `expected_bytes` value. It also reports nothing about the license or a reserved module name, which the registry checks at install.

## Module test

`fps-agent module test` runs every scenario of a module, client against server, in memory, and says why a session fails (AGT-36). It needs no root, no socket, no process, and no controller.

```bash
fps-agent module test DIR [--modules DIR] [--scenario NAME] [--transcript DIR] [--write-expected-bytes] [--seed N] [--json]
```

The command runs the module check first and stops with its findings on an error. It then compiles the scenarios with the functions that a run uses, and runs each session as a scenario instance of the interpreter with the native functions, the extension, and the TLS profiles of a run. Time is paused (the tokio feature `test-util`), so a `delay` and a timeout cost nothing. The code is in `engine/fps-agent/src/module_test`.

| Subject | What the command does |
|---|---|
| Parameter sets | The `vars` of the scenario, then each integer parameter alone at `minimum`, `minimum + 1`, `default`, and `maximum`. Without `minimum` the low end is 1, or the default when that is below 1. Without `maximum` the high end is ten times the default. A parameter with `enum` takes each value. When `*_min` passes `*_max`, the partner gets the same value |
| Sessions | A set runs as many sessions as fit into 12 MiB of work, at most 4096 and, for the defaults, at least 32. 32 run at a time, fewer when they are large. Every session has its own id, so its random data differs |
| Seed | Printed in the first line, set with `--seed`. The session ids depend on the names of the scenario and the set, so `--scenario` with the seed repeats a failure |
| Limits | A value above 4 MiB (4194304) is skipped and named. So is a set whose session moves more than 256 MiB or makes more than 200,000 sends |
| Failure | Scenario, parameters, flow, side, action path as in the file, what the action waited for, the count of bytes that came, the first bytes escaped, and for an `expect` the usual cause when the session shows it. When the defaults fail, the other sets do not run |
| Skipped | A scenario with a flow that has no server side, and a module without scenarios |

`unread-bytes` is an error with exit code 1: bytes that one side sent and the other never read, such as a reply that is longer than its length says. It is a warning in one case: the last read of the reader is an `expect pattern` that ends in the middle of a line, with only `delay` and `close` after it. Such a side looks for a marker, such as a status code, and hangs up without the rest, as the probes of `strike` do.

| Warning | What it finds |
|---|---|
| `expected-bytes` | An `expected_bytes` value that differs by more than 5 percent from the measured payload of a session with the defaults. `--write-expected-bytes` replaces that number in the manifest and leaves every other byte. Without the option no file changes |
| `parameter-bound` | The defaults pass, and a value of the manifest makes a module function refuse its argument or an `expect pattern` pass its buffer limit. The exit code stays 0 |
| `late-data` | At most 1 percent of the sessions of a set fail on a timeout, and the same session passes with longer timeouts: a random delay of the other side can pass `timeout_ms`. A run fails the same share. A larger share is a failure |

`--transcript DIR` writes, for one session of each scenario with the defaults, `<scenario>.<flow>.client-to-server.bin`, `<scenario>.<flow>.server-to-client.bin`, and `<scenario>.sends.txt` with the order of the sends. TLS flows show the plaintext. The exit code is 0 for a pass, with or without warnings, 1 for a failure, an error of `unread-bytes`, or an error of the check, and 2 for a wrong command line.

A pass does not prove the protocol:

- Both sides of a scenario have one author. A header length that no `expect` reads by can be wrong and pass. A capture of a run and a protocol decoder find that.
- Extra bytes are found only when no `expect` consumes them. An `expect pattern` that searches for a line end after a body takes surplus bytes that precede the line end.
- A side that reads with `expect min_bytes` takes whatever arrived, and the report says that a long reply cannot be found there.
- The network in memory has no segmentation, loss, or delay, and no `host` of a `connect` matters.
- A session samples the random data. A fault that depends on a rare value can pass with one seed and fail with another.

## Allocator

On x86_64 Linux the `fps-agent` binary allocates with jemalloc (`tikv-jemallocator` 0.6.1, which holds jemalloc 5.3.0, AGT-33). The agent that ships is a static musl build, and the allocator of musl has one lock for the whole process: at 100,000 new sessions a second it completed 4% of them. The allocator of glibc completes them, but keeps the memory of an overload, so the guard below refused sessions later (#915). The other binaries, the library and its tests, and other targets keep the system allocator. jemalloc fixes the page size at build time, so an aarch64 build made on a 4 KiB host would abort on a 64 KiB kernel.

`.cargo/config.toml` compiles the settings `dirty_decay_ms:10000,muzzy_decay_ms:0` into jemalloc. Freed pages that stay unused for about 10 s leave resident memory with `MADV_DONTNEED`, and the guard does not count them. jemalloc runs no background thread here, so it purges an arena only while the arena is used. These two values are also the defaults of jemalloc 5.3, and the build fixes them so that a new release cannot change them unseen. Cargo reads the file from the working directory upward, so build from inside the checkout. The variable `_RJEM_MALLOC_CONF` overrides the settings at run time, for a diagnostic.

`run` and `connect` write one line on standard error when they start, with the figures that jemalloc itself reports: `fps-agent: allocator jemalloc <version>, dirty decay 10000 ms, muzzy decay 0 ms`, or `fps-agent: allocator system`. The bytes that the guard budgets for a session side were measured before this change.

The start line names the allocator that serves, not the one that is linked: it says `system` when a block of 8 MiB does not raise jemalloc's `pactive` (#927, `tests/allocator_system.rs`). `fps-agent --version` and `-V` print `fps-agent <version>`.

## Memory guard

Bug 754: at overload the agent grew until the kernel's OOM killer ended it, with no verdict. A guard now sits between the TCP workers and their transport (`engine/fps-agent/src/memory.rs`, both backends). It counts the live TCP session sides of the process and refuses a new side when the sides would pass the ceiling, which is the budget divided by the cost of a side, or when the host's available memory is under a floor (checked every 10 ms).

- **Budget:** `--memory-limit auto` (the default) takes the available memory, the smaller of `MemAvailable` and the cgroup headroom, times 7/8, less 256 MiB. A cgroup counts the page cache as used, so the headroom leaves out the inactive file pages (`inactive_file` of `memory.stat`, v1 `total_inactive_file`), which the kernel reclaims before it kills (bug #765). The monitor reads that file only for a cgroup whose raw headroom is under the floor of the brake; the read at the start of a guard, which derives the budget, always does. Cache on the active list still counts as used. `tests/memory_cgroup.rs` fills a 320 MiB cgroup with page cache and needs root; without it the test says so and passes, as on a hosted runner. The first guest run (PR head 20626684) was OOM killed at 15.67 GB with a reserve of 1/16, because loaded runs cost more per side than the held figures below. A process that runs one side only takes half, because the QA-06 kernel arm runs both sides on one guest. Since bug 772 that half is taken from 3/4 of the available memory less 256 MiB (`shared_budget_of`), not from 7/8: the kernel holds the sockets of every live side outside the process, and the two processes of the kernel arm were OOM killed at 6.2 to 6.4 GB each on a guest with 15.3 GB available, just under the 6.55 GB that 7/8 gave each. AF_XDP, which runs both sides in one process, keeps 7/8. `--memory-limit SIZE` (for example `12GiB`) sets the budget of the process, and `off` removes the guard.
- **Closed loop cap.** A closed loop schedule starts every missing session, a worker at most 1,024 in one pass and the next ones once those have been polled (bugs #867 and #911, see [Concurrency objectives](Engine.md#concurrency-objectives)), and a started session that the guard refuses still holds its task while it waits to retry. The client workers therefore get `max_concurrent`, the client share of the ceiling split by their asks. The held sessions that the cap never starts are counted as `never started`.
- **Process brake and bounded refusal waits (bug 772).** The ceiling counts live sides at a cost measured on held sessions, and a session in flight under overload costs more (the kernel arm of 2026-11-29 reached a peak of 277,432 live sides on the client at 121,000 sessions/s and was killed with 6.2 to 6.4 GB resident, over 22 KiB a side). Beside the ceiling and the host brake, the monitor thread reads `/proc/self/statm` every 10 ms, and a new side is refused when the resident size of the process grew by its whole budget since the guard started (report field `process memory`). One side always passes, as under the host brake. Two more bounds cover starts that are not live sides. A refused `connect` waits out the 20 ms pause with its task and session state, so an open loop refuses at its rate and holds rate times pause of them (2,800 at 140,000/s, more when the thread runs late): at most 256 wait now (`PAUSE_SLOTS`), the rest fail at once. Every open loop client worker also gets `max_concurrent` of its rate share of the ceiling plus 2,048 (`START_SLACK`), so starts whose task the thread has not run yet cannot pile up, and the schedule drops the start beyond that (`CapPolicy::Skip`) and the guard counts each one as refused, so a level that did not carry its offered load is not sustained (bug 780). The cap uses the client share of the ceiling (`room`, half of it for a process that runs both sides). Deferring the start instead would have run it late, when a session closed, and let a level pass with up to 10% of its steady load held back. Test `tests/memory_overload.rs` runs an open loop client at 40,000 sessions/s against a kernel loopback server that listens and never accepts, with a budget of 8 MiB: the process grew by 90 MiB before (30 MiB at 5,000/s, 53 MiB at 20,000/s, so with the rate) and by about 32 MiB after, whatever the rate.
- **Refusals are failures, and counted.** A refused `connect` waits 20 ms and fails with `OutOfMemory`, for an open loop worker only while fewer than 256 wait, and for every refusal of a closed loop worker, whose starts its cap bounds (bug 780: a refusal that failed at once was restarted at once, so the worker spun), so the client counts a failed session with the reason `resource_limit` (CON-760). A refused `accept` resets the peer, which counts its own failure. The run log carries `memory guard: ceiling ... refused N (ceiling a, memory pressure b, process memory p, of them accepts c, never started d, held back by the open loop cap h)` (the last field is bug 780: the starts that the open loop cap dropped), and since bug 772 a cause line that names each reason with its figure (`refused N session sides (A at the ceiling of C live sides, H starts that the open loop cap held back, B because the host's available memory fell under F MiB, to L MiB, P because the process grew by its budget of M MiB)`), and any refusal makes the verdict `fail` (exit code 1). UDP sessions are not guarded.
- **Counters for the controller (CON-760).** Every snapshot holds `sessions.not_started` (held sessions that never start, and starts that the open loop cap held back) and `sessions.accepts_refused` (accepts that the server side reset), both 0 without a refusal. The controller fails the run when one is above 0, or when a session failed with `resource_limit`. A cap of the plan that is lower than the cap of the guard is not counted.
- **In the controller mode,** `fps-agent connect` runs the same guard, takes the same `--memory-limit` flag (`Config.memory`), and logs the start line, a warning when held sessions never start, and the end line with the counts (a warning when anything was refused).
- **Cost of a session side before bug #759**, measured on a veth pair, release build, `valgrind --tool=massif` for the allocation sites: kernel 72 KiB resident per process plus about 2 KiB of kernel socket memory (74 KiB); AF_XDP 150 KiB for both sides in one process (75 KiB a side). 64 KiB of each side is the zero filled discard buffer of `expect bytes` in `fps-interp` (`DISCARD_CHUNK`), which every held session keeps while it waits. Closed sessions free their memory: 10,000 sessions/s on AF_XDP for 13 s settled at 51 MiB.
- **Per session in flight at a rate R:** the live sides are R times the session lifetime, each at the cost above, so a session that lasts 100 ms at 100,000/s needs 10,000 sessions, 1.5 GB on AF_XDP. Under overload the lifetime is not bounded by the scenario, which is why the ceiling counts live sides and not the rate. At overload on AF_XDP the measured cost per live side was about 87 KiB.
- **What 16 GiB carries** (guest fps-qa06, PR head 31860831, 9 of 9 runs): AF_XDP ceiling 165,000 to 170,000 sides, so 81,000 to 83,000 held sessions. Kernel about 90,000 sides per process, 88,000 to 91,000 held, limited mostly by the pressure brake. The levels of 400,000 held and AF_XDP at 100,000 sessions/s end with exit code 1, a `memory guard:` line, and no OOM kill. Those figures predate bug #759. Since bug #759 the discard buffer starts at 4 KiB and widens only when a read fills it. Measured on a veth pair with a release build, a held side costs 15.5 KiB of RSS plus about 4 KiB of kernel memory on the kernel backend, and 15.3 KiB on AF_XDP (before: 72 plus 2 KiB, and 75 KiB). The guard divides by 20 KiB (kernel) and 18 KiB (AF_XDP), which gives, on 16 GiB with 15.5 GiB available, a ceiling of about 298,000 sides per kernel process (half of the 3/4 budget of bug 772, see above; the 7/8 figure of 349,000 was the ceiling before it) and 388,000 held AF_XDP sessions; the guest figures follow the rerun.

## Tests

| Level | Test | What it shows |
|---|---|---|
| Unit | `src/*.rs` | Plan parsing, durations, criteria on both sides of a snapshot, tree digests, native function registration with module settings and the path checks, and a UDP client and server over loopback whose series carry the side label |
| Component | `tests/standalone.rs` | The example plan on loopback pools with high ports passes with sessions of both modules on both sides, and every series of a snapshot line carries the `side` label with the client and the server series next to each other. A failed criterion gives fail, a server only run reports the server side, and the criteria count the client side, which is half of a total over both sides. A changed digest, version, or backend is an error. A plan with the `zone_file` setting of a copy of the dns module passes because the zone answers its name, and the same plan without the setting fails. A setting with `..`, a path outside the module directory, or a missing file ends the run |
| Component | `tests/extensions.rs` | A module `xmod` ships the WAT built test extension of `fps-wasm`. A plan with a TCP and a UDP scenario that call it runs through the agent: the good sessions succeed on both sides, and every session of the looping TCP and UDP scenarios fails with `extension_error` and no other reason, on the same threads and the same compiled extension. A module without an extension starts no engine, garbage as `extension.wasm` and a catalog that differs from the manifest refuse the plan with an error that names the module, a changed `extension.wasm` fails the tree digest, and one that is swapped after the digest matched is never compiled (the plan loads with the digested bytes). A `manifest.yaml` swapped after the digest matched is never parsed (AGT-17), a manifest that a writer flips during repeated loads never gives a catalog other than the digested one, and a tree without a manifest is a manifest error |
| Component | `tests/module_test.rs` (AGT-36) | `module test` on small modules that the test writes: a reply one byte short and three bytes long (also over TLS), an echo of a stored value, a wrong `expected_bytes` and `--write-expected-bytes`, both sides waiting, a failure inside a loop inside a branch, a flow without a server side, the transcript, and a repeat with the seed. The first party modules must pass at every parameter set or be named as skipped, with one session per set and a limit of 1 MiB |
| Component | `tests/first_party.rs` | A plan with an smtp, an imap, and a pop3 scenario, which lists no `content` module, runs on loopback pools with the real module trees and passes with sessions of the three modules. The mail scenarios take their messages from the content functions, so the sessions fail when the registry lacks `content`. The `ftp` scenario `mixed_session`, with a control flow and three spawned data flows, runs through `run` and gives at least one full instance of four succeeded client sessions. The `ssh` scenarios `interactive_shell` and `scp_upload` (AGT-17) run a real key exchange and an encrypted transport through `run` and give succeeded client sessions, which they do only when every session side has its own `Ssh` value. The `sip_rtp` scenario `call_pcmu` (AGT-20), a UDP SIP dialog with a spawned UDP media flow, runs through `run` and gives at least four succeeded client sessions, two per whole call. The tests take no lock and run in parallel (AGT-18): the ftp data ports of the test are drawn from a range in which the seeded draws never repeat, because two concurrent instances that draw the same data port reset one of the two connections. The ignored tests `repeat_the_ftp_test`, `repeat_the_ssh_test`, and `repeat_the_mail_test` run each test 50 times in a row, side by side (`cargo test -p fps-agent --test first_party -- --ignored repeat`). The unit tests of `modules.rs` resolve every function of every first party manifest through the registry, and the tests of `assemble.rs` cover the check on the flows of a scenario |
| Component | `tests/select.rs` | Backend selection on the fake system roots (AGT-22). The report carries the kernel release and a `selected_backend` that is an entry of `backends`: AF_XDP on the fixtures with AF_XDP sockets and native XDP on every port (`virtio-guest`, `two-numa`) since TRN-31, where every port reports its mode, and the kernel backend on the others, where no port reports an XDP mode. The input follows the weakest port with a driver name of each fixture. A forced AF_XDP backend on a host without kernel support is a `ForcedUnsupported` error and never a fallback, and the kernel backend can be forced everywhere. The binary exits with code 2 and the message of the error before it dials, an unknown `--backend` value is a usage error, and a forced kernel backend goes on to dial and logs the selection. The unit tests of `src/select.rs` use a fake `HostCapabilities` and cover the input, the weakest port, the mapping to the proto enums, and the per port mode of an AF_XDP selection. None needs root or a network card |
| Component | `tests/virtual_ports.rs` | Ports without a driver name (bug #823) on the fake roots `ice-docker`, `veth-only`, and `bridge-host`: the boot selection of each, a plan on a bridge that falls back unforced and is refused forced, a plan on `e1000e` ports that a forced agent still runs, and the standalone mode, which checks no port. `tests/session.rs` runs the forced refusal through a session. No root |
| Component | `tests/afxdp_veth.rs` | A forced AF_XDP run on a veth pair in a namespace (AGT-24, AGT-25), as root. The example plan names `BACKEND_AF_XDP` and binds its two ports to the two ends of the pair. The run follows the selection and refuses a kernel plan on an AF_XDP agent. `start_backend` binds an AF_XDP queue on each end through `fps_datapath::Datapath` and reads the mode back from the sockets (native attach, copy mode, `XDP_MODE_NATIVE`), `report` writes it into `PortInfo.xdp_driver_mode`, a 4096 byte TCP session between a client host and a server host crosses the pair through the queues with every byte checked, and the standalone `run` logs the bound mode of each port. Since AGT-25 the run then completes: the plan keeps the http1 and dns entries on two plan workers with an OS profile on each pool, every session of both modules passes (client and server counts equal, no failure, verdict pass), and the lane report shows the TCP frames and the UDP datagrams that went through the AF_XDP queues. Since AGT-28 the file holds the same run over IPv6 pools (`a_forced_af_xdp_run_over_ipv6_pools_starts_the_datapath_on_a_veth_pair`): both pools have only an IPv6 prefix (`fd00:1::/64` and `fd00:2::/64`), so every frame of the run is IPv6, and the checks are the same, including the byte checked session between two IPv6 hosts and the peer address of the accepted session. The AF_XDP socket takes the frames before the IP layer, so the test needs no IPv6 in the kernel. The test runs itself through `sudo -n`, skips when it cannot, and `CI=true` or `FPS_REQUIRE_AFXDP=1` turns a skip into a failure |
| Component | `tests/afxdp_router.rs` | A forced AF_XDP run of the http1 and dns entries through the agent with a kernel router between the arms (AGT-26), as root. Two namespaces: the agent on `oa` and `ob`, a router with forwarding and an empty neighbor table on `ra` and `rb`. The client pool is 10.0.0.0/24 with gateway 10.0.0.1, the server pool 10.0.1.0/24 with gateway 10.0.1.1, and no neighbor entry exists anywhere. Every session of both modules passes on both sides, each arm asks for its gateway, the router answers (one resolution each, none failed, the gateway as the only entry), and the router namespace holds the hosts of both pools afterwards, learned from the traffic. Runs in the `rust` job of `ci.yml` with `CI=true`, and in the `afxdp` job of `trn.yml` once that job lists it. |
| Component | `tests/afxdp_dhcp.rs` | `dhcp_clients.yaml` through a forced AF_XDP agent with a DHCP server in the router namespace (AGT-23), as root. Two namespaces: the agent on `eth1` and `eth2`, a router on `r1` (10.201.0.1, the DHCP server) and `r2` (48.0.0.254). The 200 clients lease before the first session, no session fails, and every client address that the server side saw is a leased one, none in 240.0.0.0/4. Runs in the `rust` job of `ci.yml` with `CI=true`. |
| Component | `tests/afxdp_veth.rs`, lanes (AGT-30) | `four_workers_on_a_veth_pair_with_four_queues_run_on_four_lanes` makes a veth pair with four queues on each end (`ip link add ... numrxqueues 4 numtxqueues 4`), a plan with four workers of two client hosts and one server host each, and a forced AF_XDP run. The port reports four bound queues, the layout holds four lanes with the hosts of one worker each, every lane carries TCP frames and DNS datagrams, and the datagrams of the lanes add up to the DNS sessions of the run. `tests/datapath_run.rs` runs the same on in memory links with two and three queue pairs, and `lanes::tests` cover the division of workers on fake plans, without a device |
| Component | `tests/stack_second.rs` (AGT-32) | `fps_agent::run::run_with_backend` runs the whole loop of `fps-agent run` on in memory queues, without root. A forced AF_XDP run of 3 s prints 3 stack second lines for the seconds 0 to 2, a second apart, and each carries the old fields and the fields of AGT-32 with no key twice. Each line carries the `lk_*` lock keys (TRN-41) and has exactly one `stack lock lane N second T` line for its lane. The lane lines carry the measured sleep and the timer slack read back (the slack of the thread that started the lane with no flag, the flag value with `--lane-timer-slack-ns`), and the stack second line `sleep_ns` of at least 30 us a sleep (TRN-41 round 4, step 4). The log opens with the settings line, with `diagnostic 1` for a flag, and a flag on the kernel backend ends the run with an error. Both lines end with the sessions handed over and the offers at a full queue (TRN-46). Unit tests cover the schedule (`run.rs`), the hub figures (`transport.rs`: the 1,025th session of a call that takes none is not reset and arrives after the call took one, in order, a session that no call takes is counted after the grace, a task that blocks the hub thread 50 ms shows a lag of at least 40 ms), the thread times (`threads.rs`), the flags (`main.rs`), and the equality of the settings with main when no flag is given and the one field that each flag changes (`backend.rs`) |
| Component | `tests/datapath_transport.rs` | The datapath as a `Transport` on in memory links (AGT-25), with no root and no device. Two workers listen on one port with one server host each, and each gets the sessions of its own host, with the addresses of the session and bytes both ways. A call for several hosts takes the sessions of all of them, a connection to a host that no call holds is reset, a host cannot be listened on twice, a port stays open for the next waiter after the last call dropped, and a listen on port 0 gets a port of the transport's choice that closes with its call. UDP does the same with `listen_datagram`, and drops a datagram for a host that nobody listens for. `shutdown` ends the listeners and refuses new ones. A session that is queued for a dropped call goes to the next call (bug #807), and a kernel listener that closes resets the connection in its backlog |
| Component | `tests/afxdp_veth.rs`, receive only queues (AGT-31) | `four_workers_on_ports_with_eight_receive_queues_and_foreign_frames_run_on_four_lanes` joins the two ends through a bridge in a second namespace, each end with eight receive queues, whose ports set the receive queue of each TCP frame from the client port (`tc` `skbedit`, or the bridge chooses when the kernel lacks `act_skbedit`). A forced AF_XDP run with four workers starts four lanes, the port line names `rx_only 4:copy,...`, every session passes, and the lane summary shows `handoff_in` and `handoff_out` above zero, `rx_only_frames` above zero, and `handoff_dropped 0`. `backend::tests::four_lanes_on_ports_with_more_receive_queues_complete_every_session` runs the same through `start_on_queues_with` on `spread_pair` ports, without root |
| Component | `tests/datapath_run.rs` | The example plan (http1 and dns, two plan workers, so two server workers on 8080 and two on 53) through the agent on the datapath over in memory links (AGT-25): `prepare_on` as an agent that selected AF_XDP, `backend::start_on_queues`, `Prepared::start_on`. Every session of both modules passes on both sides, the lane report shows the TCP frames and the UDP datagrams, an unknown `os_profile` is a plan error at `prepare`, and `Active::abort` stops the transport and closes its ports. It runs in the `rust` job and needs no root |
| Component | `tests/tls.rs` | The https scenarios of `http1` (TLS 1.3 with chrome-136, TLS 1.2 with safari-18.5) run through the agent and pass with a criterion on the server side, whose value equals the server total and not the client one. A plan that names an unknown profile is refused at prepare. A client process and a server process with one seed trust each other, and another seed is refused. A capture started with `export_tls_keys` decrypts every https session with the key lines of the file alone, and one without has no secrets block. Three handshakes through one registry against a server that issues tickets keep one ClientHello shape, the tls series of that run carry the port names of the plan, `mail-client` sends no ALPN extension and otherwise the ClientHello of `firefox-139`, and the new server profiles complete handshakes with clients that offer ALPN and with one that does not |
| Component | `tests/signing.rs` | The signature check of module loading with the CTL-11 vectors, see [Signed modules](#signed-modules) |
| End to end | `tests/controller_e2e.sh`, `make test-agt-controller` | The real controller and the real agent: the first party `http1` module (`single_fetch`), the `dns` zone file setting with its negative control, an `smtp/relay` run (AGT-13) that installs the first party `content` and `smtp` modules in both and passes with succeeded smtp sessions, and an `http1/https_fetch` run (AGT-14) that passes with criteria on the server side, with a negative control whose impossible server side criterion fails the run, an `ssh/interactive_shell` run and an `ssh/scp_upload` run (AGT-17) that install the first party `ssh` module and pass with succeeded ssh sessions, an `smb2/download` run and an `smb2/upload` run (AGT-19) that do the same for `smb2` on the ports 18687 and 18688 (the script has no root for port 445), a `sip_rtp/call_pcmu` run (AGT-20) on the SIP port 18689 and the RTP range 28000 to 28998 that passes with succeeded sip_rtp sessions, whose capture of the port name `server0` holds UDP only and RTP packets (version 2, payload type 0, 160 bytes of payload), a test on two agents with a second agent identity, whose sessions all arrive and finish (AGT-39), and the captures of AGT-12 through `POST /v1/runs/{id}/captures`: on a dns run with port 18681, with a port that no session uses, and with the port name `server0`, and on an https run with `export_tls_keys` true and false. Each is stopped with `POST .../captures/{id}:stop` and downloaded, and the script checks the content type, the size, the SHA-256 against `Capture.files[].digest`, the packet count, and a small pcapng reader (and tshark when installed) finds only UDP packets of the port, no packet for port 9, and a decryption secrets block (type 0x0A) with `CLIENT_TRAFFIC_SECRET_0` only in the file with `export_tls_keys` |
| End to end | `tests/netns_smoke.sh`, `make e2e-agt` | The example plan, unchanged, runs in the QA-01 harness with the server side in the server namespace and the client side in the client namespace |
| Component | `tests/split.rs` (AGT-39) | The split examples of CON-41: the destinations of the whole pool, the refusals of `--side` and of AF_XDP, the fallback, a client run and a server run over loopback with as many sessions on both sides, and the criteria of the servers. `tests/run_control.rs` holds the lifetime of a server agent under a controller. No root |
| End to end | `tests/netns_split.sh` | `split_client.json` and `split_server.json`, unchanged and without `--side`, on two machines of the harness with a router between them, and a second run whose sessions are all open 10 seconds after the load and succeed, and a third run in both directions in which each agent serves the other. Root, about 2 minutes. CI job `standalone-netns` |
| End to end | `tests/netns_check.sh` | Each message of the check of the host against its expected text, and the commands of each message run as printed, after which the fault is gone. Root, about 30 seconds. CI job `standalone-netns` |

The end to end test routes the plan pools `16.0.0.0/24` and `48.0.0.0/24` through the routing namespace and adds a local route for each pool in its namespace. A local run with a debug build completed 38,107 sessions, 34,299 of `http1` and 3,808 of `dns`, on both sides without a failure, which matches the planned load. The workflow [`agt.yml`](https://github.com/alrawi/FixingPointSystem/blob/main/.github/workflows/agt.yml) runs it as root on `ubuntu-24.04`.

## Controller session

AGT-02 added the agent side of the control protocol. The agent dials the controller and serves no gRPC service, as CON-06 decided. The command below registers the agent and serves the commands of the controller until SIGINT or SIGTERM.

```bash
fps-agent connect --controller http://127.0.0.1:7443 --agent-id local \
  --modules contracts/examples/modules [--root DIR] [--side both|client|server] [--backend kernel|af_xdp] [--label site=lab] \
  [--redial-limit SECONDS] [--capture-dir DIR] [--capture-retention SECONDS] \
  [--module-trust-store FILE] [--dev-modules] [--installed-modules-only] \
  [--cert-dir DIR [--tls-ca FILE] [--tls-ca-sha256 HEX] [--enroll-address HOST:PORT] \
   [--enroll-token-file FILE | --enroll-token-env NAME]]    # https:// controllers
```

The binary detects the host capabilities, adds the installed modules of `--modules` with their tree digests and the `--label` pairs, and calls `Register` with its state and plan. It then opens the `Session` stream with the token that `Register` returned, sends a heartbeat at the interval of the response and at once after every state change, and serves `prepare`, `start`, `stop`, `update_rates`, `start_capture`, `stop_capture`, and `fetch_capture`. Logs are JSON lines on standard error from `tracing`. Since CTL-27 the controller requires mutual TLS unless it runs with `insecure_plain_grpc`, so the agent dials an `https://` address with a certificate, see [Mutual TLS and enrollment](#mutual-tls-and-enrollment), and an `http://` address only against a controller in that mode.

### Generated types

`build.rs` compiles `contracts/proto/fps/agent/v1/agent.proto` with `protox` and `tonic-prost-build`, so the build needs no `protoc`. The module `fps_agent::pb` holds the messages, the client stub, and the server stub, which the tests use for a fake controller. `fps_agent::convert` turns the `Plan` of a `prepare` command into the plan type of the standalone mode and back, and turns an `fps-stats` snapshot into a `CounterSnapshot` through its proto3 JSON mapping. Both modes therefore run the same plan checks and send the same counters.

### State machine

The module `fps_agent::session` keeps the agent state in one structure behind a mutex that the session task and the run driver thread share. No lock is held across an `.await`.

| Command | Allowed in | Effect |
|---|---|---|
| `prepare` | `IDLE`, `STOPPED`, `FAILED` | `PREPARING` at once, then `PREPARED` after the plan checks, the module digests, and the worker assembly on a dedicated thread |
| `start` | `PREPARED` | `RUNNING` at once, and the run driver thread starts the workers at once or at `start_at` |
| `stop` | `PREPARED` | Releases the plan and answers with `IDLE` |
| `stop` | `RUNNING`, `STOPPING` | A ramp down moves to `STOPPING`, an abort resets every session, and the answer carries the final snapshot once the workers end |
| `stop` | `STOPPED` | Answers again with the final snapshot of the run |
| `update_rates` | `RUNNING` | Sets the target of the whole agent for each named mix entry, see [Run time rates and captures](#run-time-rates-and-captures) |
| `start_capture` | `RUNNING` | Starts a capture of the sessions that begin from now on |
| `stop_capture` | Any state that holds the plan | Ends the capture and answers with the digest of its file |
| `fetch_capture` | Any state that holds the plan | Answers with the size, digest, and chunk size of a finished capture file, then uploads it, see [Capture download](#capture-download) |

Any other pair fails with `ERROR_CODE_FAILED_PRECONDITION`, and a `plan_id` that does not name the loaded plan fails with `ERROR_CODE_NOT_FOUND`. A plan that breaks a rule or names another agent fails with `ERROR_CODE_INVALID_ARGUMENT`, a module digest, version, or tree that does not match fails with `ERROR_CODE_FAILED_PRECONDITION`, a plan with more workers than cores fails with `ERROR_CODE_RESOURCE_EXHAUSTED`, and a backend or flow kind that the run path lacks fails with `ERROR_CODE_UNIMPLEMENTED`. A failed command leaves the state unchanged. A worker that fails moves the agent to `FAILED`, and the next heartbeat carries the reason in `message`. A run that ends on its own moves to `STOPPED` and sends the final snapshot and a heartbeat.

The run driver thread reuses the run path of the standalone mode. `run::prepare` checks and assembles a plan, `Prepared::start` starts the server workers and then the client workers, and `Active` samples, stops, and finishes the run. The standalone command `fps-agent run` uses the same three steps, so the two modes cannot drift.

### Snapshots, reconnection, and the heartbeat timeout

The driver sends one aggregate `CounterSnapshot` per `counter_interval`, numbered from 1 for each run. A snapshot that the agent takes while the connection is down waits in the agent and goes out on the next session, so the sequence continues across sessions and the controller drops duplicates. Command results belong to the session that received the command, and the agent drops them when that session ends.

After a lost connection the agent dials again with exponential backoff from 200 ms up to 10 s and calls `Register` with its current state and plan, so the controller resumes the run. `Register` and the open of the session stream are bounded at 5 s (`CALL_TIMEOUT`, bug #637): a call that never returns counts as a transient failure against the redial limit, so a refused or dead connection cannot hold the agent in `Register`. The [Redial policy](#redial-policy) section describes the jitter, the reset after an abort, and the limit. A watchdog compares the time since the last message from the controller with the heartbeat timeout of `Register`. When the timeout passes, the agent aborts any run, releases the plan, moves to `IDLE`, ends the session, and dials again.

### Kernel requirement

The agent needs the socket option `IP_LOCAL_PORT_RANGE`, which Linux offers from release 6.3, so that every worker can take source ports from its own range. Decision D12 item 3 lets the agent refuse an older kernel. `fps-agent connect` and `fps-agent run` read `proc/sys/kernel/osrelease` under the same injectable `SystemRoot` as capability detection, before they detect anything else or dial. A release before 6.3 ends the process with exit code 2 and this message on stderr, with the release of the host in place of `5.4.0-150-custom`.

```text
fps-agent: error: kernel 5.4.0-150-custom is too old: the agent needs the IP_LOCAL_PORT_RANGE socket option, which requires Linux 6.3 or newer (decision D12 item 3)
```

An unreadable or malformed release is an error too, and the check never passes on a guess. The command `fps-agent capabilities` still reports any kernel, so an operator can inspect an old host. Distribution kernels that backport the option under an older version number are refused as well, because the check compares versions and does not probe the option.

### Backend selection

`fps-agent connect` selects its transport backend after the kernel check and before the first dial (AGT-22). The module `fps_agent::select` builds the `SelectionInput` of `fps_backend_afxdp::select_backend` (TRN-14, see [Backend selection](Transport.md#backend-selection)) from the detected `HostCapabilities` and maps the answer to the contract types of CON-32. The selection reads facts that detection already collected. It opens no AF_XDP socket and probes no device, so it needs no privilege.

| Input | Source |
|---|---|
| `forced` | `--backend kernel` or `--backend af_xdp`, and `None` without the flag |
| `kernel` | `KernelFacts::default()` |
| `af_xdp.kernel_support` | `HostCapabilities::af_xdp`, true only for `Supported`, so an `Unknown` kernel does not offer AF_XDP |
| `af_xdp.transport_available` | `AfXdpFacts::default()`, which copies `fps_backend_afxdp::TRANSPORT_AVAILABLE`, and `true` when the operator forces AF_XDP (AGT-24) |
| `af_xdp.driver` | the weakest port that has a driver name |

The weakest port decides, because every port of a run must keep up. A port takes `ZeroCopy` or `Native` from the driver table of detection and `Generic` for a driver that the table does not list as native. Detection reads the name from the device of the interface in sysfs, and an interface without a device has none: a bridge, a bond, a VLAN interface, a veth end, `docker0`. Selection runs before any plan says which ports carry data, so it skips such a port (bug #823). A host with ports and none with a driver name gives `Generic`: the unforced agent stays on the kernel backend, and `--backend af_xdp` is accepted. A host without a port offers `None`. Every interface but the loopback is a port, the management interface too.

**Ports of the plan (bug #823).** An agent that selected AF_XDP reads the ports of the host again at `prepare`, so an interface that was made after the start counts, and `backend::check_ports` compares them with the ports of the plan:

| Port of the plan | Unforced agent | Forced to AF_XDP |
|---|---|---|
| No driver name | The run uses the kernel backend, with the port in the cause | Refused at `prepare`, with the port and that it has no driver name, so AF_XDP would run in generic mode there |
| A driver with generic XDP only (`e1000e`) | The run uses the kernel backend | Runs on AF_XDP, as the operator asked |
| Native XDP, or a port that the host does not list | No change | No change |

The reading of the decision on bug #823 is this: "a forced AF_XDP is accepted and the bind decides" holds for a port with a driver name. A port without one is accepted at boot and refused at `prepare`, because nothing later refuses it (the attach falls back to generic XDP) and the run would measure generic mode without saying so. The standalone `run` selects no backend and checks no port, so a plan on a veth pair runs there as before.

The agent reports the result in the registration.

| Field | Value |
|---|---|
| `Capabilities.kernel_release` | The release string of the kernel, such as `6.8.0-45-generic` |
| `Capabilities.selected_backend` | `BACKEND_KERNEL` or `BACKEND_AF_XDP`, always one entry of `backends` |
| `PortInfo.xdp_driver_mode` | `XDP_MODE_UNSPECIFIED` unless the selected backend is AF_XDP. Then each port reports its own driver table mode, so a mixed host shows which port is slow |

The mode in the registration is the hint of the driver table. The contract documents `xdp_driver_mode` as a hint that no reader may select from, and the controller does not. The mode that a bound socket reads back at run time comes from the backend when a run starts it, see [Starting the selected backend](#starting-the-selected-backend).

Since TRN-31 `TRANSPORT_AVAILABLE` is true, so an agent that nobody forced selects AF_XDP on a host whose kernel offers AF_XDP sockets and whose ports that have a driver name all take XDP in the driver (at least one has a name), and the kernel backend on every other host, with the cause in the reason (`fps-agent capabilities` prints it as `selection_reason`). The selection and fallback rule:

- Without `--backend` the rules choose. When they choose AF_XDP, a plan that the datapath refuses runs on the kernel backend, and the agent logs the cause and reports the backend that ran in the heartbeat, see [A plan that the datapath refuses](#a-plan-that-the-datapath-refuses), which lists the shapes that fall back.
- A DHCP pool runs only on a user space backend: a client pool that leases runs on AF_XDP, and the kernel backend refuses a plan with a leasing pool, see [DHCP client pool](#dhcp-client-pool).
- `--backend af_xdp` and `--backend kernel` force a backend. A forced backend never falls back: a plan that the datapath refuses is refused with the cause, and a backend that the host cannot run fails the boot.
- The fallback decides on the shape of the plan, at `prepare`. A run whose AF_XDP queues do not bind or whose XDP program does not attach fails at its start with the step and the cause and does not fall back; `--backend kernel` runs it on the kernel backend.

An operator who forces AF_XDP gets it on a host whose kernel and driver can run it (AGT-24), because the agent sets the transport fact for a forced run whatever the constant says. A forced backend that the host cannot run is refused, and it never falls back to the other one, so a benchmark does not measure the wrong backend. The agent then stops before it dials, with exit code 2 and the error of the selection, for example on a guest whose kernel has no AF_XDP sockets:

```text
fps-agent: error: backend selection failed: backend af_xdp was forced but is unsupported: the kernel offers no AF_XDP sockets
```

An unknown `--backend` value is a usage error. The agent logs the selection once as a JSON line with the fields `backend`, `reason`, and `kernel`. `fps-agent capabilities` prints `kernel_release`, `selected_backend`, and the `selection_reason` of the default choice. The command `fps-agent run` has no selection: its plan names the backend.

#### The default on a KVM guest

The vetting agent decided on 2026-12-14 that the QA-06 run of that day on the guest fps-qa06 met the rule of the owner, and TRN-31 set the default, see [The default on a KVM guest](Transport.md#the-default-on-a-kvm-guest) for the rule and the figures. What a user of the default gets on that guest (8 vCPU, eight workers, copy mode on virtio-net):

- **Held level.** 140,000 new sessions per second is the session rate that the AF_XDP backend holds, the level of record of TRN-41. In the hold runs of the deciding run AF_XDP held 154,000 and the kernel backend 90,000 (ratio 1.71), but a run of 1,800 s at 154,000 fell in second 19, so 154,000 is not stated as held. By the level of record the ratio to the kernel backend is 1.56 (140,000 against 90,000).
- **An open loop above the held level falls.** A load that stays above the held level falls for as long as it lasts. A step of 2 s to 1.25 times the held level (175,000 from 140,000) fell in 3 of 7 runs of 2026-12-14 and left no trace in the other four. With no flag it returned in two of four runs and fell in the other two, where the rate was back about 52 and 56 s after the step. With a SYN timeout of 1 s it returned in two of three runs, and its one fall had not come back when the load ended 60 s after the step. Bug #815 carries it. Plan an open loop at or below the held level, or the run measures the generator and not the device under test.
- **Throughput.** 22.59 Gbit/s on AF_XDP against 68.64 on the kernel backend, a ratio of 0.33, which the rule accepts. For bulk throughput tests on virtio, start the agent with `--backend kernel`.
- **One worker.** The session rate with one worker is 15,004 on AF_XDP against 19,997 on the kernel backend, a ratio of 0.75.

### Starting the selected backend

A run starts the backend that the agent selected and not the one that its plan names (AGT-24). `fps-agent connect` keeps the selection in `Config::backend`, and `run::prepare_on` hands it to `backend::resolve`, which accepts a plan that names the same backend or none and refuses a plan for another one with `ERROR_CODE_FAILED_PRECONDITION`: an agent that selected the kernel backend does not run a plan for AF_XDP, and the reverse. `assemble` takes the resolved backend as an argument and no longer reads `plan.backend`. The standalone mode has no selection, so there the plan names the backend, as before. DPDK, or a plan with no backend in the standalone mode, ends at `prepare` with `ERROR_CODE_UNIMPLEMENTED`.

`Prepared::start_backend` starts the backend when the run starts, and the workers start after it.

- The kernel backend needs nothing: the workers open kernel sockets.
- The AF_XDP backend (`backend::start_af_xdp`) opens one AF_XDP queue per lane on the interface of the client pool and on the interface of the server pool, gives each pair to a lane of `fps_datapath::Datapath` (TRN-27), and starts the lane threads. The own stack then answers ARP and serves the host slices of the plan on the queues. Since AGT-30 the lanes follow the workers of the plan, see [Lanes](#lanes).

A plan that the AF_XDP backend serves has the topology `TOPOLOGY_APP_SIM` and runs both sides in one process, because the own stack wants two links. Its mix uses one client pool and one server pool, they sit on two different ports that name an interface in `PortBinding`, and both pools use one address family, IPv4 or IPv6, and the same VLAN. The server pool has static addresses. The client pool may lease its addresses (see [DHCP client pool](#dhcp-client-pool)). A pool with only an IPv4 prefix runs over IPv4, and a pool with only an IPv6 prefix runs over IPv6, so a client pool and a server pool that end up in different families are a plan error at `prepare` (AGT-28). A pool with both prefixes is refused (AGT-29), because `assemble` would pick its IPv4 hosts and run over IPv4 alone. TCP and UDP flows both run (TRN-29, AGT-25), over IPv4 and IPv6 (TRN-30, AGT-28). The gateway of an IPv6 pool turns the neighbor resolution on as for IPv4, and the datapath then asks for it with neighbor solicitations (TRN-35). `assemble` checks all of this at `prepare`, before a queue binds, and names the package that adds a missing feature. A host pool that names an `os_profile` that the own stack does not know (`windows11`, `linux6`, `macos14`) is a plan error at `prepare`.

The backend reads the mode of each port from the bound sockets, not from the driver table: `BoundPort` holds how the XDP program is attached and the bind mode of every queue, and maps them to the contract enum.

| Attach | Queues | `xdp_driver_mode` |
|---|---|---|
| generic hook | any | `XDP_MODE_GENERIC` |
| driver | all in zero copy | `XDP_MODE_ZERO_COPY` |
| driver | any in copy mode | `XDP_MODE_NATIVE` |

A veth pair attaches in the driver and binds in copy mode, so a port reports `XDP_MODE_NATIVE`. `StartedBackend::report` writes the bound mode into the `PortInfo` whose name is the interface, in place of the hint, and the run logs one line per port. The standalone mode writes `fps-agent: backend af_xdp bound port client0 interface dpa attach native queues copy xdp_driver_mode XDP_MODE_NATIVE`, and `connect` logs the same fields as a JSON line. The registration comes before any plan, so it keeps carrying the hint of the driver table. Since AGT-29 the heartbeat carries the bound mode of each port of the started plan in `run_ports`, see [A plan that the datapath refuses](#a-plan-that-the-datapath-refuses).

The workers run on the datapath since AGT-25, see [Workers on the datapath](#workers-on-the-datapath).

### Lanes

The AF_XDP backend starts one lane per plan worker that owns hosts, up to the queue count of each port (AGT-30). Lane `k` runs on queue `k` of both ports, on a thread of its own, with its own own stack. `AfXdpSettings::lanes` is the most lanes to start, and 0, the default, lets the plan decide. The queue count of a port is the smaller of the `rx-*` and `tx-*` entries under `/sys/class/net/<interface>/queues`, and the agent takes the smaller count of the two ports. An interface that the sysfs does not show is unknown, and the agent tries the lanes it wants and steps down when a queue does not bind.

`fps_agent::lanes::plan_lanes` divides the workers, in the order of their ids, into as many groups as there are lanes, and the first groups take the remainder. A lane serves the smallest range of each of the two pools that holds the ranges of its workers, so a client host reaches only the server hosts of its own lane, and a worker sends to the server range that it owns, which stays inside its lane. A worker that owns no hosts in either pool gets no lane. The agent starts one lane over the whole pools, as before AGT-30, when

- the plan has one worker, or a port has one queue, or a pool has one host,
- a worker with a rate owns no server range, because it sends to the whole server pool, which several lanes cannot serve,
- the workers of a lane own no host in one of the pools, or
- the ranges of two lanes overlap.

`AfXdpBackend::lane_layout` and `StartedBackend::lane_specs` return the layout (the worker ids and the host ranges of each lane), the run logs one `started a datapath lane` line for each, and the standalone mode logs the frames that each lane carried. `backend::start_on_queues` takes the lanes from the plan in the same way and leaves the queue pairs beyond the lane count unused.

### Promiscuous mode

A physical NIC drops a unicast frame whose destination MAC is not its own, and the hosts of a plan use synthetic MACs, so on an Intel E810 (`ice`) every session failed until the port was promiscuous (bug #828). A virtio port behind a bridge does not filter, which is why no guest run showed it. Since bug 828 `start_af_xdp` opens each port with `PortConfig::promiscuous` set (the default), and `fps_backend_afxdp::open_port` holds the interface in promiscuous mode for as long as the port is open, see [Promiscuous mode](Transport.md#promiscuous-mode). The agent adds nothing to restore at the end of the run: the kernel releases the hold when the last queue of the port drops, also when the agent crashes or is killed, and an interface that was promiscuous before stays so. The port line of the log ends with `promiscuous yes`, and `BoundPort::promiscuous` carries it. No contract field changes.

### Receive only queues

A device that chooses the receive queue of a frame itself (virtio_net with vhost multiqueue) does not know the lanes, and an AF_XDP socket sees only the frames of its own queue, so a lane that served queue `k` alone lost most of its frames (bug #746). Since AGT-31, `start_af_xdp` opens each port with `fps_backend_afxdp::open_port`, which counts the receive queues after the XDP program attached (virtio_net raises 8 to 16 at that moment) and binds every one that is not a lane queue for receive only (TRN-38). The agent hands those sockets to the datapath through `Datapath::start_on_queues` and `fps_datapath::RxOnly`, and the lanes pass each frame to the lane that owns it over rings. The lane limit does not change: the lanes follow the workers and the smaller queue count of the two ports, read before the attach. `DatapathConfig::handoff` stays on.

The port line of the log names the lane queues and the receive only queues with their bind modes. The first part keeps its form, and the new keys follow `xdp_driver_mode`:

```
fps-agent: backend af_xdp bound port client0 interface dpa attach native queues copy,copy,copy,copy xdp_driver_mode XDP_MODE_NATIVE lane_queues 0,1,2,3 rx_only 4:copy,5:copy,6:copy,7:copy
```

The line ends with `promiscuous yes` (or `no`), see [Promiscuous mode](#promiscuous-mode). A port without receive only queues prints `rx_only none`. `BoundPort` has the fields `lane_queues` and `rx_only` for it, and `xdp_driver_mode` still follows the lane queues. The lane summary adds the handoff counters, summed over the client and the server arm, in the `key value` form that `bench/qa06` reads: `handoff_out`, `handoff_in`, `handoff_dropped`, `unowned`, and `rx_only_frames`. `backend::start_on_queues_with` takes the receive only queues of in memory ports (`fps_backend_afxdp::memory::spread_pair`), and `start_on_queues` is the call with none. No contract field changes.

### Measurement figures and settings (AGT-32)

A forced AF_XDP run of `fps-agent run` writes one `fps-agent: stack second T key value ...` line for every second of the run, whatever the snapshot interval. The schedule advances by one second from its own value, so a tick that comes a few milliseconds early no longer skips a line (65% of the lines of the first guest runs were missing), and a thread that stood still for more than a second starts the schedule again from the clock. The line stays `k v` pairs, which `bench/qa06` reads without a change. It names the thread that falls behind:

| Fields | What they are |
|---|---|
| `passes`, `busy_passes`, `sleeps` | The passes of the lane threads summed, so the empty passes are `passes` minus `busy_passes`, and the passes that slept |
| `sleep_ns` | The measured time of those sleeps, a total summed over the lanes (TRN-41 round 4, step 4): each lane thread reads the monotonic clock before and after each sleep, so `sleep_ns / sleeps` is the length of one sleep, `idle_sleep` plus the timer slack and the wake up |
| `lane_cpu_ns`, `lane_runq_wait_ns` | CPU time and run queue wait of the lane threads, as before |
| `hub_*`, `sworker_*`, `cworker_*` `_threads`, `_cpu_ns`, `_runq_wait_ns`, `_slices` | The CPU time, the time that a thread was runnable and waited for a CPU, and the slices of the hub thread (`fps-dp-hub`), of the server workers, and of the client workers, summed over the threads of the group. The main thread of the agent reads them once a second from `/proc/self/task` by thread name, so no task runs on the worker runtimes. The side of a worker is the lowest bit of the number in its thread name (`fps-worker-<id>`, `fps-udp-<id>`). Linux keeps 15 characters, so the side of a plan worker numbered 39 or more can be wrong. A kernel without `CONFIG_SCHEDSTATS` gives zeros |
| `hub_routed` | TCP sessions that a lane handed to the queue of a `listen` call, a total (the hub did before TRN-46). A session that a dropped call parked counts again when the next call takes it (bug #807) |
| `hub_reset_queue_full` | TCP sessions reset because the queue of their call (1,024) was full, a total. Since TRN-46 a full queue holds the session in the accept queue of its lane, so it reads 0 for TCP |
| `accept_handed` | Sessions that the lane threads handed to the queue of a call, a total (the sum over the lanes; the `stack lock lane` line has the figure of its lane) |
| `accept_full` | Sessions that waited in the accept queue of their lane because the queue of their call was full, or because an earlier session of their host waited, each counted once, a total |
| `hub_reset_no_call` | TCP sessions reset because no call took them within the 2 s grace, or because the park of the port was full, a total |
| `hub_queue_depth_max` | The deepest queue of a call that a routed session found, in the second |
| `hub_lag_max_us` | The largest delay of a timer of 1 ms on the hub runtime, in the second. A task of the hub that holds its thread shows here, and the timer costs the hub about one wake up a millisecond |
| `hub_busy_ns` | The time that the hub runtime spent in tasks, a total that the runtime updates when its thread parks |
| `hub_first_lag_us` | The time of the first timer delay of the hub above 10 ms in the second, in microseconds of `CLOCK_MONOTONIC` (TRN-41 round 4). 0 means none in this second. It is taken and reset by the reader of the second, as `hub_lag_max_us` is, and it is on the same clock as the first event times of the `stack lock lane` lines, so the hub and the eight stacks compare |
| `pass_max_second_us`, `lane_busy_ns` | The longest lane pass of the second over all lanes, and the busy time of the lane passes, a total (TRN-41) |
| `lk_<kind>_calls`, `_contended`, `_wait_ns`, `_holds`, `_hold_ns` | The stack lock by caller (TRN-41), totals since the start summed over the lanes. `<kind>` is `pass` (the lane thread), `accept` (a task that waits in `accept` of a stack: the hub before TRN-46, since then only the calls of `Datapath::listen`), `connect`, `session` (the workers' read, write, shutdown, abort, drop) or `monitor` (the counters). A call is contended when it found the lock taken, and its wait is then timed. A hold is timed for every call except a lane pass that moved nothing, so `holds` of `pass` is smaller than its `calls` |
| `lk_<kind>_wait_max_ns`, `_hold_max_ns` | The longest wait and the longest hold of that caller in the second, the largest over the lanes. They start again each second |
| `send_calls`, `send_frames`, `send_ns`, `send_max_ns` | The sends of the lane passes outside the stack lock (TRN-41 round 4): calls of `send_batch`, frames handed to the link, and their time, totals summed over the lanes; `send_max_ns` is the longest send of the second, the largest over the lanes, and starts again each second |
| `lk_pass_hold_b0` to `lk_pass_hold_b15` | The histogram of the hold of the lane pass, a total summed over the lanes: bucket 0 is under 1 us, bucket k from 1 to 14 is 2^(k-1) to under 2^k us (bucket 14 is 8,192 to under 16,384 us), and bucket 15 is 16,384 us and over |

The first line is written at the start of the run, and a run whose clients still finish when the load ends adds lines for those seconds.

Each `stack second` line is followed by one `fps-agent: stack lock lane N second T` line for every lane, with `T` the second of the line before it: exactly one line per lane per second. It carries `pass_max_second_us`, `lane_busy_ns`, the four `send_*` figures, the same `lk_*` keys and the 16 buckets, for that lane alone. Since TRN-41 round 4 it also carries the first event times of that lane's stack in the second of the line, each in microseconds of `CLOCK_MONOTONIC` with 0 for none in that second. They reset each second, like the `lk_*_max` figures: the reader of the second takes each one and starts the next, so a time is that of the first event of its second and a later line does not repeat it. `first_pass_us` is the first busy pass above 16 ms, `first_pass_hold_us` the first hold of the stack lock by a pass above 4 ms, `first_wait_pass_us`, `first_wait_accept_us`, `first_wait_connect_us`, `first_wait_session_us`, `first_wait_monitor_us` the first wait above 2 ms of each kind of caller (one constant, `FIRST_WAIT_US` in `engine/fps-tcp-own/src/lockstat.rs`, which is set from the raw logs), and `first_accept_queue_us` the first accept queue of a listener of the server host above 256 connections (the queue of one listener, not the sum over listeners). The hub's `hub_first_lag_us` on the `stack second` line is its first timer delay above 10 ms, reset the same way. It also carries the lane thread's own `lane_cpu_ns`, `lane_runq_wait_ns`, and `lane_slices` (CPU time, run queue wait, and time slices from `/proc/thread-self/schedstat`, totals). Since TRN-41 round 4, step 4 after `lane_slices` it carries `lane_sleeps`, `lane_sleep_ns` (the sleeps of that lane and their measured time, totals) and `lane_timer_slack_ns`, the timer slack that the lane thread read back with `PR_GET_TIMERSLACK` after it set `--lane-timer-slack-ns` (with no flag it set none, so this is the slack that the thread inherits, 50,000 for a default thread; 0 where it cannot be read). The lane summary at the end of the run (`fps-agent: stack lane N ...`) carries `sleep_ns` and `timer_slack_ns` after `sleeps`. Since TRN-46 the lane line and the `stack second` line end with `accept_handed` and `accept_full`. The lane line does not match the `stack second` pattern, so a reader of the `stack second` lines (`bench/qa06`, `first_mover.py`) does not see it. `tests/stack_second.rs` checks the `send_*` and `lk_*` keys on the stack second line and the one lane line per lane per second. It also checks the first event keys on the lane line and `hub_first_lag_us` on the stack second line, and requires the nonzero first event times of a key to rise from line to line (a time that latched would repeat). `transport.rs` has three tests of the hub's first delay (a delay above 10 ms is noted once in a second, it resets when the second is read, and a task that blocks the hub thread sets it).

`fps-agent run` takes six flags for measurement on the AF_XDP backend. Each default is the value of `DatapathConfig::default` and `OwnConfig::default` (the spin default is 64 since TRN-41 round 4, step 2; it was 256), and a run that does not use the AF_XDP backend refuses any flag (exit code 2). The run writes one line at the start with the values in force, `fps-agent: stack settings lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0` (the field `lane_timer_slack_ns` since TRN-41 round 4, step 4; its default 0 is the inherited slack), where `diagnostic` is 1 when any value is not the default.

| Flag | Field | Default | Range |
|---|---|---|---|
| `--lane-spin-passes N` | `DatapathConfig::spin_passes`, the empty passes that a lane spins before it sleeps | 64 | 0 to 4,294,967,295 |
| `--lane-idle-sleep-us N` | `DatapathConfig::idle_sleep`, the sleep after the spin, in microseconds | 30 | 0 to 1,000,000 |
| `--lane-timer-slack-ns N` | `DatapathConfig::lane_timer_slack_ns`, the timer slack that each lane thread sets for itself at its start (`PR_SET_TIMERSLACK`), in nanoseconds; 0 sets none and leaves the thread with the slack it inherits (50 µs by default on Linux). A setting for measurement: main keeps the inherited slack, and `1` is how slack 1 against the inherited slack is read (TRN-44) | 0 | 0 to 10,000,000 |
| `--tcp-backlog N` | `OwnConfig::backlog`, the connections of a port that handshake or wait for an accept | 4096 | 1 to 1,000,000 |
| `--tcp-rto-ms N` | `OwnConfig::rto_us`, the timeout before the first round trip sample, which is the SYN and SYN-ACK timeout. `min_rto_us`, the floor of an established connection, stays 200 ms | 200 | 1 to 60,000 |
| `--lanes N` | `AfXdpSettings::lanes`, the most lanes, where 0 lets the lanes follow the workers | 0 | 0 to 256 |

These are settings for measurement. A level that a run with any of them produced is diagnostic, never a published or compared cell. `connect` takes none of them. `engine/fps-agent/tests/host/first_mover.py LOG...` reads the stack second lines of an agent log and prints which figure passed its threshold first before the accept queue of the stacks rose (hub lag, hub run queue wait, worker run queue wait, a lane counter, a hub reset), with the table of the seconds around it.

### A plan that the datapath refuses

`check_af_xdp` refuses a plan outside the shape above, and since TRN-31 made AF_XDP the default of every host with native XDP, an agent that nobody forced must still run such a plan (AGT-29). `fps-agent connect` sets `Config::fall_back` to true when the selection chose AF_XDP by its rules (the reason is not `Forced`), and `run::prepare_selected` hands it to `backend::resolve_with_fallback`:

| Agent | Plan that `check_af_xdp` refuses | Result |
|---|---|---|
| Unforced, selected AF_XDP | any | The run starts the kernel backend. `Prepared::fallback` holds the cause, and `prepare` logs it as a warning with the plan id and the backend |
| Forced to AF_XDP | any, or a plan with a port without a driver name | `prepare` refuses the plan with the cause. `ERROR_CODE_UNIMPLEMENTED` for a feature that the datapath lacks, a port without a driver name included, and `ERROR_CODE_INVALID_ARGUMENT` for a plan rule |
| Selected the kernel backend | not checked | The kernel backend runs it, and a plan for AF_XDP is refused with `ERROR_CODE_FAILED_PRECONDITION` |
| Standalone mode | any | The plan names the backend and the agent never falls back |

The cause is the text of the refusal that a forced agent gets, so the log line of an unforced agent and the error of a forced one match. The refused shapes are: another topology than `TOPOLOGY_APP_SIM`, an agent that runs one side only, the plan of one side of a test on two agents (a server slice of `count` 0, or no rate and no client pool with hosts), more than one client or server pool in the mix, both pools on one interface or a port without an interface, a server pool that leases, two families, two VLANs, and an `os_profile` that the own stack does not know. `check_ports` adds, for an agent that selected AF_XDP, a port of the plan without a driver name or, unforced, with generic XDP only (see [Backend selection](#backend-selection)). A pool with both an IPv4 and an IPv6 prefix is refused as well: `assemble` would pick the IPv4 hosts and leave the IPv6 hosts unused, so the run would use IPv4 alone without saying so. The kernel backend serves that pool, and an unforced agent falls back to it. A plan with a client pool that leases is served by the datapath, so it falls back only for another shape. The kernel backend has no DHCP client: it refuses such a plan at `prepare` with an error that names `dhcp4` and the pool, and an unforced agent that fell back from AF_XDP adds the cause of the fallback ("This agent fell back from AF_XDP to the kernel backend because: ..."), so the user sees which shape kept the plan off the backend that leases.

`check_af_xdp` also refuses a mix entry whose scenario is on the exclusion list of the AF_XDP realism run (TRN-36): the key `excluded` of each module in `engine/fps-datapath/realism/profiles.yaml`, a scenario name with its reason. The agent includes the file at build time (`include_str!`) and parses it once, so the list cannot drift from the file that the realism job reads. The list is empty today (`dns/tcp_fallback` and `hls/vod_segments` left it with bug #688, `strike/conn_churn` with bug #689); when an entry exists, the cause names the entry and the reason. A list that does not parse refuses every plan for AF_XDP, so a broken file never lets an excluded scenario through. A unit test pins the entries, compares the built in list with the file on disk, counts the modules that have an `excluded` key in the raw text against the parsed list, and checks that each entry names a scenario file of its module. Delete an entry from the file when its fix lands, and from the test in `src/backend.rs` that pins the names (`check_against` takes a list, so a unit test still covers the refusal).

#### What the heartbeat reports

The heartbeat carries `run_backend` and `run_ports` (CON-35, ENGINE_API 0.2.7) from the moment the backend of a run is up until the plan is released:

- `run_backend` is the backend that the run started, `BACKEND_KERNEL` after a fallback, and `BACKEND_UNSPECIFIED` while the agent is idle, while it prepares a plan, and in `AGENT_STATE_PREPARED`.
- `run_ports` has one entry for every `PortBinding` of the plan in plan order: the port name, the interface, and `xdp_mode`. The mode is read from the bound sockets and is the slowest queue of the port. It is `XDP_MODE_UNSPECIFIED` under the kernel backend, and for a port that no pool of the run uses.
- Both fields stay in `AGENT_STATE_STOPPED` and `AGENT_STATE_FAILED` after the backend started, so a controller that missed a heartbeat or reconnected learns them again. A new `Prepare` or the release of the plan clears them.

The session sets them in the run driver right after `Prepared::start_backend` returns and sends a heartbeat at once. `fn heartbeat` names every field of `pb::Heartbeat`, so a field that a later contract adds stops the build and is not skipped. No reason for a fallback travels in the protocol, and the agent log (`the AF_XDP datapath refuses the plan, so the run uses the kernel backend`) says why.

Tests. The unit tests of `src/backend.rs` run every refused shape through `resolve_with_fallback` for an unforced and a forced agent, and cover the exclusion list and `StartedBackend::run_ports`. `tests/fallback.rs` runs the same shapes through `prepare_selected` on the fake system root `virtio-guest`, with the real selection of an unforced agent, which is AF_XDP since TRN-31 (`select_with_transport` gives the kernel selection of a host without the transport fact). `tests/session.rs` runs `http_smoke.yaml` through the fake controller as an unforced agent and checks the heartbeats, and a forced agent refuses it with the cause.

### Workers on the datapath

`Prepared::start_on` hands the datapath to the workers (AGT-25). `AfXdpBackend::transport()` returns a `fps_agent::transport::DatapathTransport`, which implements `fps_runtime::transport::Transport` (ENG-31) over the connector and the listeners of `fps_datapath::Datapath`. `start_on` sets it as `WorkerConfig::transport` of every TCP and UDP worker, client and server, so the sessions of the run go through the AF_XDP queues. The kernel backend leaves `transport` unset, and its workers open kernel sockets as before. `Active` owns the started backend, and `Active::finish` stops it after the workers ended. The lane reports come back in `Finished::lanes` and `RunSummary::lanes`, and the standalone mode logs `fps-agent: datapath lane 0 tcp frames N udp datagrams sent M delivered D accepted A handoff_out O handoff_in I handoff_dropped D unowned U rx_only_frames R` (AGT-31).

| Step | What the transport does |
|---|---|
| Client TCP | `Connector::connect(source, destination)` from a client host of the plan to a server host. The runtime picks both, and retries a refused connect as it does on the kernel. |
| Client UDP | `Connector::connect_udp(source, destination)`. A connect without host takes the source from the worker's client slice and the server from the server pool, as the UDP workers did for kernel sockets (`udp::source_addr`). |
| Server TCP and UDP | One `Datapath::listen_sink(port)` (TCP, since TRN-46) or `listen_udp(port)` for each port, however many workers listen on it. Each accepted session goes to the `listen` call whose addresses hold the session's `local_addr()`: the thread of the lane hands over a TCP session, and a task of the transport routes a UDP session, so two server workers on port 8080 with different hosts each get their own sessions, as two kernel sockets bound to different addresses do. |

The datapath serves a port once for all server hosts of all lanes, while the agent starts one server worker per plan worker and mix entry on the same port. The transport therefore listens to a TCP port through `Datapath::listen_sink` (TRN-46): the thread of each lane, in its pass, offers every session that finished its handshake to the port, which reserves room in the queue of the call that holds the session's host (1,024 sessions) and, after the lane let go of its stack lock, sends the session into it. No TCP session passes through the hub. A call whose queue is full has no room for its own hosts only: the session stays in the accept queue of its lane and counts in the backlog (4,096 per lane), and the lane offers it again each pass. The backlog and the SYN retransmission of the client absorb an overload, as with a kernel that has `tcp_abort_on_overflow` 0, and the agent resets no session for a full call queue. The transport still owns a Tokio runtime on a thread of its own (the hub), because a worker runtime ends with its worker. The hub keeps the datapath listeners for the whole run, the timers of the grace of parked sessions, and the UDP routing. When the run starts, the transport listens on the constant accept ports of the spawned TCP flows of the plan (`prelisten_tcp`, bug #689), so a child that dials before its server flow binds reaches a listener and waits for its call for `PENDING_GRACE`; a port that a scenario draws at run time keeps the lazy bind.

- **A port that a worker asked for by number stays open until the run ends**, also when the last worker that listened on it is gone. The data ports of the instances bind a port when a waiter comes and release it when the last waiter leaves, and a second bind of a port on the datapath fails while the first listener lives, so one listener for the run lets every later waiter bind at once. While no worker listens, the stack still completes the handshake. The lane parks the TCP session in the port for `PENDING_GRACE` (2 s, bug #688) and the port gives it to the next call that holds its host, as the server side of a spawned flow or of a second leg binds a moment after its client dialed (`dns/tcp_fallback`, `hls/vod_segments`); after the grace it resets the session, so the peer sees a reset connection. At most 256 sessions wait for one port. Nothing is left to the kernel.
- **A call that is dropped loses no queued TCP session** (bug #807). A lane can queue more sessions for a call than the call takes, and the data ports of the instances drop their listener as soon as no instance waits. The drop first closes the queue to the lanes, waits for the lanes that are sending, and then parks what is queued, all with the lock of the port held, so no later call comes between. A lane that had reserved room before the drop parks its session too. The parked sessions keep the order and the time of their arrival, so their `PENDING_GRACE` is not started again, and a session that is older than that is reset at once. The limit of 256 waiting sessions holds: above it, the sessions that arrived last are reset. A port that closes with its call (a listen on port 0) and a UDP port, which has no grace, drop what is queued. A listener that lives for the whole run is dropped only when the run ends; while it lives, a lane pays for each session one read lock of its call, which only the drop of the call writes, one clone of its handle and one clock read more; lanes that feed one call share that lock word. Three pairs of 120 s at 100,000 new sessions a second on the E810 ports of fps-qa06 showed no difference in rate, failures or CPU (2026-12-23). `hub_reset_no_call` also counts the queued sessions of a dropped call that could not be parked or whose grace ended.
- A **kernel listener** itself cannot do this: a connection that waits in its backlog is reset when the listener closes, and the next listener does not get it (`tests/datapath_transport.rs` shows both). On the kernel backend the data ports of the runtime therefore take the backlog before they close a listener (bug #914, see [Engine](Engine.md#data-ports-without-repeats-eng-26)), and the memory guard admits each of these sessions as it admits an accepted one.
- **A listen on port 0** (a SIP media port) takes a port of the transport's choice from 32768 to 60767, and the port closes with its call, so a long run does not collect one listener for each call.
- A TCP session for a host that no call holds waits for `PENDING_GRACE` for a call, and is reset after it (or at once when 256 sessions already wait). A UDP session for a host that no call holds, or whose call queue holds 1024 sessions, is dropped. A TCP session whose call queue holds 1024 sessions is not reset since TRN-46: it stays in the accept queue of its lane until the call has room.
- Two calls cannot hold one host of one port: the second fails with `AddrInUse`, which the data ports of the runtime retry for a short time.

The UDP workers of the agent (`udp.rs`) listen once for each address of their host range, as the kernel transport does, and open client sessions with `connect_datagram`. A worker without a transport keeps its kernel sockets and its kernel listeners.

The OS profile of each host pool reaches the own stack: `os_profile` of the client pool becomes `OwnConfig::client_os_profile`, and `os_profile` of the server pool `server_os_profile`, through `OsProfile::builtin` (TRN-28). The datapath has one profile for each side, so a mix that uses one client pool and one server pool, as the AF_XDP backend requires, gives each side its profile. An empty name leaves the side without a profile, and an unknown name is refused at `prepare`. On the kernel backend `assemble` sets the TTL, the MSS, and the window clamp of the profile on the sockets of each side, see [Transport](Transport.md#operating-system-profiles).

A peer behind a router needs no neighbor entry (AGT-26). When a host pool of the plan carries a `gateway`, the agent starts the datapath with `DatapathConfig::neighbors` set to `NeighborConfig::default()` and sets `OwnConfig::resolve_next_hop` for the same sides (`backend::datapath_config`). The datapath then asks for the next hop of each arm with ARP: the gateway of the pool of that arm, or the destination itself on an arm whose pool names none. It holds the first frames until the answer comes, and a router in between finds the hosts of the agent through the ARP answers of the datapath. A plan whose pools have no gateway keeps the old behavior and reads every peer from the pools, and the resolution costs nothing there. The switch is one for both arms, so one gateway turns it on for both. A client pool that leases has no gateway in the plan: its router comes from the lease inside the datapath (TRN-37), which follows the lease generation, so the agent builds no route and no neighbor table for it. A leasing pool turns the resolution on as well.

`backend::start_on_queues` starts the same datapath on queues that the caller opened, so the wiring is tested on in memory links without root, see `tests/datapath_run.rs`.

### Redial policy

Decision D12 item 11 says that an agent keeps redialing after an abort, with a backoff that restarts at 200 ms with jitter and with a limit. The type `fps_agent::session::RedialPolicy` holds the rules, and `serve` applies it after every ended session.

| Rule | Behavior |
|---|---|
| Backoff | The wait doubles from 200 ms up to 10 s |
| Jitter | Every wait is drawn uniformly from the upper half of the step, so a 200 ms step waits 100 to 200 ms and agents that lost the controller together do not dial together. The generator is seeded from the clock at process start |
| Reset | A session that opened and then ended, and every session that ended with `ABORTED`, send the backoff back to 200 ms. `ABORTED` means that another session of the same identity replaced this one |
| Limit | Failed attempts may last for `--redial-limit SECONDS`, which defaults to 300. A session that opened and ended without an abort clears the window. A failed dial and an abort start the window when none runs and leave it running otherwise, so two agents of one identity that replace each other forever still reach the limit. The value 0 means no limit |
| Exit | At the limit the agent aborts any run, releases the plan, logs `redial limit reached, the agent exits`, and exits with code 3 |

| Exit code of `fps-agent connect` | Meaning |
|---|---|
| 0 | SIGINT or SIGTERM stopped the agent |
| 2 | A usage error, an invalid controller address, a kernel before Linux 6.3, a failed capability detection, or a failure that redialing cannot fix, see [Mutual TLS and enrollment](#mutual-tls-and-enrollment) |
| 3 | The agent gave up redialing the controller after the redial limit |

A supervisor such as systemd can restart on code 3 and treat code 2 as a configuration fault.

### Mutual TLS and enrollment

AGT-08 gave the agent the TLS side of the controller (CTL-15 and CTL-27). A controller address with the scheme `https://` selects mutual TLS, and `http://` stays plain TCP for a controller that runs with `insecure_plain_grpc`. The module `fps_agent::identity` holds the code, and the tonic channel uses rustls with the ring provider, the stack of `fps-module-tls`. The owner chose the HTTPS enrollment endpoint, so no contract changed.

```bash
fps-agent connect --controller https://ctl.lab.example:8444 --agent-id edge-1 \
  --modules /var/lib/fps/modules --cert-dir /var/lib/fps-agent/pki \
  --tls-ca /etc/fps/ca.crt --enroll-token-file /etc/fps/enroll.token
```

| Flag | Default | Meaning |
|---|---|---|
| `--cert-dir DIR` | none | The directory of the key and the certificate. An `https://` controller needs it |
| `--tls-ca FILE` | none | A PEM file with the CA certificate of the controller, from `pki_dir/ca.crt` |
| `--tls-ca-sha256 HEX` | none | The SHA-256 fingerprint of the CA certificate, which the controller logs as `ca_sha256`. Colons, upper case, and a `sha256:` prefix are fine |
| `--enroll-address HOST:PORT` | host of `--controller`, port 8445 | The HTTPS listener of the controller for `POST /enroll` and `POST /renew` (`enroll_listen`) |
| `--enroll-token-file FILE` | none | A file that holds the enrollment token |
| `--enroll-token-env NAME` | `FPS_ENROLL_TOKEN` | The environment variable that holds the token when no file is named |

An `https://` controller needs `--cert-dir` and one of `--tls-ca`, `--tls-ca-sha256`, or a `ca.pem` in the directory from an earlier enrollment. An `http://` controller refuses every TLS flag, which keeps a plain connection from passing for a secure one. The token never travels on the command line, and `fps-agent` has no flag that takes it.

#### The files

The directory has mode 0700 when the agent creates it. Every file is written to a temporary name and renamed, so a reader sees the old file or the new one, and the agent refuses a key that group or others can read.

| File | Mode | Content |
|---|---|---|
| `agent.key` | 0600 | The ECDSA P-256 private key in PKCS 8 PEM |
| `agent.crt` | 0644 | The certificate that the controller issued, with the common name set to `--agent-id` |
| `identity.json` | 0644 | `not_after` and `renew_at` of the certificate as Unix seconds |
| `ca.pem` | 0644 | The CA certificate, written only by an enrollment that pinned a fingerprint |

#### Enrollment

At every dial the agent reads the directory. Without a valid certificate, or with a token file that exists, it enrolls first, which takes six steps.

1. It reads the token from the file or the environment variable. Without one it exits with the error `no enrollment token`, which names `fps-controller token` and both sources.
2. It makes an ECDSA P-256 key and a CSR with the common name `--agent-id` and no other name.
3. It connects to the enrollment address over TLS with the CA of the trust rules below, and sends `POST /enroll` with the token and the CSR.
4. It checks that the answer names its own identity, and it parses `not_after` and `renew_at`.
5. It writes the key, `identity.json`, and the certificate.
6. It deletes the token file or removes the environment variable, so the agent keeps no spent secret.

A token file that exists at a dial means that the operator wants a new enrollment, for example after `fps-controller revoke`, so the agent enrolls again over a valid certificate. The agent deletes the file after every enrollment, which makes a leftover file always new. A token in the environment enrolls only when no valid certificate exists, because the variable survives a restart.

#### Trust

The CA is the only trust anchor of both connections, and the agent never reads the system roots. It resolves the CA in this order: the file of `--tls-ca`, the `ca.pem` that an earlier enrollment stored, and the fingerprint of `--tls-ca-sha256`. With a CA file and a fingerprint, the file must hold a certificate with that fingerprint.

A fingerprint without a CA file has no CA certificate before the first enrollment, so the agent checks the enrollment endpoint during the TLS handshake, before it sends the token (AGT-10). Since CTL-31 the controller presents the leaf and the CA on the enrollment listener. A custom rustls `ServerCertVerifier` (`PinnedVerifier` in `src/identity.rs`) looks for the certificate with the pinned SHA-256 among the certificates after the leaf. It refuses the handshake when there is none. Otherwise it makes a root store of that one certificate and delegates to the webpki verifier of rustls, with the intermediates that remain and the server name of the address that the agent dialed, so the leaf must chain to the pinned CA, be valid, carry the server authentication usage, and name the address. The handshake signatures use the algorithms of the crypto provider as usual. A refusal ends the connection before the HTTP request, so an endpoint of another CA, an endpoint that presents only its leaf, and an endpoint whose leaf does not chain to the pinned CA never see the token. After the answer the agent still requires that its `ca_pem` holds the pinned certificate before it writes `ca.pem`. A CA file stays the safer choice, because it does not depend on the controller sending its CA, and an older controller that sends only the leaf makes a pin alone fail with `the endpoint presented no certificate with the pinned fingerprint`.

#### Renewal

A task checks `identity.json` and calls `POST /renew` when `renew_at` has passed. The request presents the current certificate over mutual TLS and carries a fresh CSR for the same key, because the files change one at a time and a new key would leave a window with a mismatched pair. The renewal runs on its own HTTPS connection and never touches the open session, so the agent never redials just to renew, and decision D12 item 12, which drops the plan with a lost session, holds. A renewal during a run is harmless, and it keeps a long run from outliving its certificate. The next dial reads the new files. A failed renewal retries with a wait from 5 s to 60 s, also after the certificate expired. When the controller refuses the renewal, the agent logs the reason, and the next dial enrolls again if a new token exists.

An agent that was off or asleep holds an expired certificate (bug #1015). A dial then calls `POST /renew` first, which the controller accepts for 30 days after the expiry. A new token file comes before that. When the controller refuses the certificate with HTTP 401, or a controller before 1.1.1 refuses it in the handshake, the agent needs a token and ends with `the certificate of the agent expired, and no enrollment token is available`. A controller that does not answer, or that answers with a status of 500 or more, is tried again.

#### Permanent failures

Redialing cannot fix a handshake failure, `UNAUTHENTICATED`, a refused token, or a missing trust anchor, so the agent aborts any run, releases the plan, logs `the failure is permanent, the agent exits` with the reason, prints `fps-agent: error:` and the reason, and exits with code 2, which a supervisor reads as a configuration fault.

| Failure | Where it shows | Message starts with |
|---|---|---|
| The CA does not match the controller certificate, or the peer does not speak TLS | The dial | `TLS failure: invalid peer certificate: UnknownIssuer` and similar |
| The controller refuses the certificate of the agent, for example after a revocation | The first call after the dial, as an alert of TLS 1.3 | `TLS failure: received fatal alert: BadCertificate` |
| The controller refuses the certificate and closes the connection with no alert that the agent reads, twice in a row | The first call after two dials, see below | `TLS failure: the controller closed the connection right after the TLS handshake` |
| The endpoint of a pinned fingerprint presents no certificate with that fingerprint, or a leaf that does not chain to it | The handshake of `POST /enroll`, before the token | `TLS failure toward the enrollment endpoint` and `the pinned fingerprint` |
| `Register` answers `UNAUTHENTICATED` | The first call | `the controller answered UNAUTHENTICATED` |
| The token is unknown, used, or expired | `POST /enroll` | `the controller refused the enrollment token (HTTP 401)` |
| The `ca_pem` of the answer lacks the pinned certificate | `POST /enroll` | `the CA certificate does not have the pinned fingerprint` |
| No certificate, or an expired one that the controller does not renew, and no token | The dial | `no enrollment token is available` |

A pinned fingerprint that does not match is found in the handshake, so the token never leaves the agent, and the agent keeps the token file. ##### A close right after the handshake

Under TLS 1.3 a client finishes its handshake before the server checks the client certificate. A controller that refuses the certificate then sends an alert and closes the connection, and the agent reads either the alert, which is the row above, or only the close, which surfaces as an h2 or hyper `connection closed`, `broken pipe`, or `connection reset` on the first call. The first outcome was a permanent failure and the second a redial, so a refused certificate ended the agent at the redial limit, which made `tests/mtls.rs` unstable in CI.

The rule is narrow. The agent counts a session as a close after the handshake only when all of these hold: the agent presented a client certificate, the dial completed, so the TCP and TLS handshakes finished, the `Register` call is the first call of that connection, so no response arrived, and the call failed with `UNAVAILABLE`, `UNKNOWN`, or `CANCELLED` (CI saw `operation was canceled: connection closed`) whose cause chain says that the connection was closed, broken, or reset (`identity::closed_before_response`). A controller that restarts can close a fresh connection in the same way, so the agent does not exit on the first close. It dials again at once, without the backoff, and exits with the permanent `TLS failure` only when that second dial ends the same way. Anything else resets the count: a dial that fails (a controller that is down is `connection refused` and redials with the backoff), a timeout, a gRPC status from the controller, a registered session. An agent with no client certificate, that is a `http://` controller, never takes this path. The cost is one extra dial of a refused agent, and a restarting controller has to close two fresh connections in a row after their handshakes to end an agent, which the next dial then fixes by a restart of the agent.

`PERMISSION_DENIED`, which means that the inventory does not list the agent, and every unreachable controller still redial with the redial limit, because an operator can fix both while the agent runs.

### Run time rates and captures

AGT-05 serves the commands that CON-05 added in protocol 0.2.0. The agent announces `engine_api` 0.2.1, so the controller may send them.

#### UpdateRates

The command is valid in `RUNNING` only, once the workers run. A `plan_id` that does not name the loaded plan fails with `ERROR_CODE_NOT_FOUND`. The handler turns every `RateUpdate` into one `fps_sched::RateControl::update` entry. The target is the rate or the concurrency of the whole agent for the mix entry, and each registry divides it among the workers of the entry in proportion to their current targets. A mix entry that the command does not name keeps its targets, a target of 0 pauses an entry, and a positive one resumes it.

Mix entries run in two places. `fps-runtime` registers the rate handles of the TCP client workers, which `RuntimeHandle::rate_control()` returns, and `assemble.rs` now sets `FlowRef::entry` to the mix entry id, so two entries that share a scenario do not collide. The UDP workers of `src/udp.rs` build their schedules outside `fps-runtime`. They build the schedule before they report ready, register its handle in a registry of their own that `UdpRuntime::rate_control()` returns, and sleep at most 100 ms, so a paused or capped worker sees a new target within that time, as the TCP workers do. We chose to register the UDP handles, so `UpdateRates` accepts UDP entries too. `fps_agent::control::Rates` joins the two registries.

The command applies completely or not at all. `Rates::update` checks every entry, kind, and value across both registries before it stores anything, and each refusal is `ERROR_CODE_INVALID_ARGUMENT` with a message that names the entry.

| Refusal | Message names |
|---|---|
| The entry is not in the plan | `is not a mix entry of the plan` |
| The plan has the entry, but no client worker of this agent runs it, as on a `--side server` agent | `has no client worker with a rate on this agent` |
| One entry twice | `is named twice` |
| `sessions_per_second` for a `concurrent_sessions` entry, or the reverse, or no target | `runs concurrent_sessions` or `runs sessions_per_second` |
| A rate below 0 or not finite | `is not a finite number of at least 0` |

`applied_at` is the agent time at which the registries took the targets. The workers apply them on their next tick, at most 100 ms later.

#### Truncated sessions

A capture keeps the first bytes of each session, both directions together: `max_session_bytes` of the command (agent protocol 0.2.14, BUG-1046), from 1 byte to 32 MiB, and 1 MiB when it is 0. From 1.2 the capture says when a session was longer (BUG-986):

- The first frame of the session has a comment in the file. Wireshark shows it.
- `StopCaptureResult` has `sessions_truncated`, `bytes_truncated`, and `session_limit_bytes` (agent protocol 0.2.12). The REST answer has the same names for each agent file, and a `note` in words.

The agent counts while it joins the ring. So the numbers are those of the file: a session that the port filter refused does not count, and neither does a session of a ring file that was removed. These sessions are no part of `dropped`, which counts sessions that are not in the file at all.

#### StartCapture

The command is valid in `RUNNING` only. The capture needs a `capture_id` of 1 to 128 letters, digits, dots, underscores, and hyphens that does not start with a dot, because the id names files, and a `capture_id` that is already in use in the plan fails with `ERROR_CODE_FAILED_PRECONDITION`. The agent runs one capture at a time, and a second `StartCapture` while one runs fails with `ERROR_CODE_FAILED_PRECONDITION` as well.

The engine sees session bytes and no packets, so the agent captures sessions and not an interface. `fps-capture` samples every session (`EveryNth(1)`), synthesizes Ethernet, IP, and transport frames around the bytes, and writes them into a bounded ring. A capture that starts in the middle of a run reaches the workers through `fps_capture::CaptureCell` (re-exported as `fps_agent::control::CaptureCell`), a cell with one atomic flag and the current `Capture` that the TCP and UDP workers share, see [One cell for TCP and UDP](#one-cell-for-tcp-and-udp). A worker reads it once per session, when the session opens, so a run without capture pays one atomic load per session, and a session that opens right after `StartCapture` is recorded. A session that was already open is not.

| Field of the command | What the agent does |
|---|---|
| `port` | Empty records every session. Otherwise the name of a port of the plan, or a server port, a list, or a range of ports, see [Port filter](#port-filter). A text that is none of these is `ERROR_CODE_INVALID_ARGUMENT` |
| `filter` | Empty only. The agent has no pcap-filter compiler, so any expression is `ERROR_CODE_INVALID_ARGUMENT`, the code that the contract gives for a filter that the agent cannot compile |
| `snap_length` | 0 only. A positive value is `ERROR_CODE_UNIMPLEMENTED`, because the capture keeps whole sessions |
| `max_bytes` | Ends the capture once the packets written hold this many bytes, without framing. Only the sessions that the port filter keeps count. 0 means no limit |
| `max_duration` | Ends the capture after this time. Absent or 0 means no limit |
| `max_session_bytes` | How much of each session the file keeps, see [Truncated sessions](#truncated-sessions). 0 means 1 MiB. Above 33554432 is `ERROR_CODE_INVALID_ARGUMENT`. The memory for sessions that are not yet written does not grow with it, so long sessions side by side can fill it and count in `dropped_memory`. A larger value also copies more bytes on the workers, so keep it at the default for a test of speed |

The agent refuses what it cannot honor, so it never records more than the controller asked for. The ring holds at most `file_bytes * max_files` of packets, 64 MiB by 8 files, so the oldest sessions of a long capture leave the file. Sessions that the writer queue cannot take, that do not fit a ring file, or that find no memory (see below) are dropped and counted.

**Memory (BUG-1024).** The sessions that are not yet written, open and queued together, hold at most the smaller of 256 MiB and an eighth of the memory that is available when the capture starts, counted as their recorded bytes and 96 bytes for each read, write, or datagram. A session that would pass the budget, or that begins when it is full, is not recorded and counts in `dropped_memory`. A session that is still open when the capture ends frees what it recorded at its next read or write. Beside the budget the writer holds one more copy of the one session that it writes, about 35 MiB for a session of 32 MiB. The [memory guard](#memory-guard) of the run does not count this memory. The agent has no option for the budget.

**The limits in short.** A capture ends at `max_bytes` (100 MiB when the request names none). The file is a little larger, because packet framing and sessions that were already waiting to be written come on top. It holds at most the ring of 8 files of 64 MiB, and above about 150 MiB of `max_bytes` the oldest sessions can be removed. A single session records at most `max_session_bytes` of data, 1 MiB when the request names none. The report of the run says which of these limits a capture met ([Controller](Controller.md#what-a-capture-held-from-12)).

Both sides of a conversation are in one capture when the agent runs client workers, because a client session holds both directions. A process with server workers only, such as `--side server`, captures its server sessions. With `export_tls_keys` the key log lines of the TLS sessions go into the file as decryption secrets blocks, see [TLS profiles](#tls-profiles), so such a capture is as sensitive as a private key. The agent creates its capture directory with mode 0700.

#### Port filter

The REST contract of `startCapture` requires a `port`, the name of a port of the test configuration (`network.ports[].name`), and the agent protocol calls it the name of a `PortBinding` of the plan. AGT-12 adds a second form, because a test usually thinks of a capture as "the DNS traffic". `fps_agent::portfilter::PortFilter::parse` reads the `port` of the command in this order.

1. Empty: every session, as before.
2. The name of a port of the plan, such as `client0`: the sessions that run between hosts of the pools that sit on that port. A session matches when its client address or its server address lies in the IPv4 or IPv6 prefix of such a pool.
3. A server port of TCP and UDP: one port (`53`), a comma separated list (`80,443`), a range (`8000-8999`), or a list of both (`53,8000-8999`). A session matches when its server port is in the set, for TCP and UDP alike. A port is a decimal number from 1 to 65535, a range must not end before it starts, a list has at most 64 items, and spaces around an item are ignored.
4. Anything else, such as `nope`, `0`, `70000`, `90-80`, or `80,,81`, is `ERROR_CODE_INVALID_ARGUMENT`, and the message lists the ports of the plan.

A name wins over a number, so a port of the plan that is called `53` is a name. The `filter` field (a pcap-filter expression) stays refused.

**Where the filter acts.** The agent gives the capture the filter, and `Capture::begin` asks it once for every session that the sampler picked, with the client and server end of the session (BUG-1024). A session that does not match is never recorded: it takes no memory, it does not count towards `max_bytes`, it cannot push a matching session out of the ring, and it is in no count. So a port with no session leaves a valid file with a section header and an interface description and no packet. With a port whose pools lease their addresses, the lease is read when the session begins.

#### StopCapture

The command names the plan and the capture. It is valid in every state that holds the plan, and it is idempotent: a capture that ended at a limit, at the end of the run, or at an earlier `StopCapture` answers again with the same result. A `plan_id` or `capture_id` that the agent does not know fails with `ERROR_CODE_NOT_FOUND`. A thread ends the capture and answers when the file is ready, so a long join does not hold up the heartbeat. The run end ends every capture too, after the workers ended and every session reached the writer.

**What the digest covers.** `StopCaptureResult` carries one digest, and the ring holds several files. The agent joins the ring files, oldest first, into one pcapng file by concatenating them, which the pcapng format allows because every ring file is a complete section. `bytes` is the size of that file, `digest` is `sha256:` and the lowercase hex SHA-256 of its bytes, and `packets` counts its enhanced packet blocks. The file is the deterministic result of the ring, so the digest does not depend on a tar header or a clock. A capture with no session is a valid file with a section header and an interface description. `dropped` counts sessions that the capture could not record, because the controller needs a number and the agent cannot know how many packets a dropped session held. Sessions that rotated out of a full ring are not in the file and not in `packets`.

**Why it ended and what it lost (BUG-1024, agent protocol 0.2.13).** `dropped` is the sum of `dropped_overflow`, `dropped_oversize`, `cut_at_stop`, `dropped_memory`, and `dropped_evicted`. `ended_by` names the first cause of the end: a `StopCapture` command, `max_bytes`, `max_duration`, or the end of the run. A `StopCapture` that comes after the capture ended does not change it. The ring files are removed once the joined file is written.

**How the controller gets the file.** CON-13 defines the transfer, which the owner chose to run over the agent connection: the controller sends `fetch_capture` with a start offset and a single use transfer id, and the agent opens the client streaming `UploadCapture` call and sends the file in chunks of at most 256 KiB, ending with the size and the digest of `StopCaptureResult` ([Contracts](Contracts.md)). The agent reports `engine_api` 0.2.2 and serves `fetch_capture`, see [Capture download](#capture-download). The file stays on the agent at the path below, and the agent logs the path, the packets, and the digest at `info` level (`capture file ready`). The directory is `--capture-dir`, which defaults to `fps-agent-captures` under the temporary directory of the process.

```text
<capture dir>/<plan id with each other byte as _>-<8 hex digits of sha256(plan id)>/<capture id>.pcapng
```

The function `fps_agent::control::capture_path` computes it. Starting a capture removes the files of an earlier capture with the same plan and capture id, so a reused id never mixes two captures.

A failure to write the file is `ERROR_CODE_RESOURCE_EXHAUSTED`, never `ERROR_CODE_INTERNAL`, because the contract moves an agent to `FAILED` after `ERROR_CODE_INTERNAL`, and a full disk must not end a healthy run.

#### Capture download

`fetch_capture` is valid in every state that holds the plan and leaves the state unchanged. The command names the plan, the capture, a `start_offset`, a single use `transfer_id` of 1 to 128 letters, digits, dots, underscores, and hyphens, and an optional `max_chunk_bytes`. The session loop checks it and answers at once with `FetchCaptureResult`: the `total_bytes` and `digest` that `StopCaptureResult` reported and the chunk size, which is the smaller of `max_chunk_bytes` and 262144 bytes and 262144 when the command says zero. Only after that answer is queued on the `Session` stream does the agent open `UploadCapture`, so the controller always knows the transfer before the call arrives.

| Command | Answer |
|---|---|
| Unknown plan, unknown capture, a capture that ended without a file, or a file that the retention removed | `ERROR_CODE_NOT_FOUND` |
| A capture that has not ended | `ERROR_CODE_FAILED_PRECONDITION` |
| `start_offset` above the size of the file, or a missing or malformed `transfer_id` | `ERROR_CODE_INVALID_ARGUMENT` |
| Another transfer is in flight | `ERROR_CODE_RESOURCE_EXHAUSTED` |

A `start_offset` equal to the size is valid, and the upload then holds the `open` and `end` messages and no chunk. The upload is a task of the session that carried the command. It reuses the tonic channel of that session, so the call rides the same TCP connection and the same mutual TLS identity as `Session` (AGT-08), and it ends when the session ends. It sends `open` with the `transfer_id`, the session token, the capture id, and the start offset, then chunks with ascending offsets from `start_offset` to the end of the file with no gap, and `end` with the `total_bytes` and the digest of the whole file. A reader task feeds a channel of two messages, so HTTP/2 flow control stalls the file read when the controller reads slowly, and the heartbeat and the command results go on, because the call is its own HTTP/2 stream and the task never holds the session loop. A file that ends early or cannot be read resets the call, which the controller sees as a broken transfer. The agent logs `capture upload finished` with the `received_offset` and `verified` of the controller answer, or `capture upload refused or broken`.

The agent serves one transfer at a time. The finished file is immutable: the transfer holds the file open and checks its size against `StopCaptureResult` before it answers.

**Retention.** `--capture-retention SECONDS` sets how long a finished capture file stays on the agent, counted from the moment the joined file was written. The default is 86400 seconds (24 hours), and 0 keeps every file. A sweep a few times within the retention deletes the expired files, including the files of captures of an earlier plan, which no command finds any more. A file with a transfer in flight is never deleted: the sweep skips it, and it goes at the first sweep after the transfer ended. Starting a capture whose id an earlier run of the same plan used would replace that file, and fails with `ERROR_CODE_FAILED_PRECONDITION` while a transfer reads the old file. After the retention, `fetch_capture` answers `ERROR_CODE_NOT_FOUND`, and `stop_capture` still answers with the old digest, because the retention changes no state of the capture.

#### One cell for TCP and UDP

`fps_agent::control::CaptureCell` is `fps_capture::CaptureCell` (ENG-19, AGT-10). `Prepared::start_with` gives the same cell to the `RuntimeConfig` of the TCP workers (`cfg.capture`) and to the UDP workers, so one `StartCapture` records the sessions of both transports from the next session on. A process that runs clients and servers records the client side only, because a client session holds both directions, so its server runtime gets a cell that stays empty and the UDP workers skip their server sessions, as before. A process that runs servers only records them. The test `a_fake_controller_changes_rates_and_reads_a_capture` parses the pcapng file of a plan with an HTTP entry on TCP and a DNS entry on UDP with its own reader and finds TCP packets on the HTTP port and UDP packets in the one file.

### Session tests

| Level | Test | What it shows |
|---|---|---|
| Unit | `src/convert.rs` | The example plan survives the round trip through the generated types, and unknown enum numbers, negative durations, and list parameters are errors |
| Component | `tests/session.rs` | An in process fake controller drives prepare, start, and stop over loopback and receives numbered cumulative snapshots and a final snapshot, out of order calls fail with their codes, a bad plan leaves the state unchanged, a run continues across a reconnection and stops on its own, and a silent controller makes the agent release the plan |
| Component | `tests/run_control.rs` | A fake controller changes the rates of a TCP entry and a UDP entry of a running plan, and the new rates show in the snapshots, refused updates change nothing, a pause and a resume work, and the capture commands answer with the codes above. The controller starts a capture in the middle of the run, stops it, locates the file below the capture directory, reads it block by block, and checks the size, the SHA-256, and the packet count of the result. A second capture ends at its time limit with no `StopCapture`, and a third ends with the run and answers after it. The first capture stops at rest (AGT-18): the test pauses both entries and waits until `sessions.concurrent` is zero, because a session that is open at the stop ends after the writer has gone and the capture counts it in `dropped`. `a_capture_that_loses_sessions_reports_them_as_dropped` shows that a really lost session reaches `StopCaptureResult.dropped`, with a ring file too small for the HTTP sessions, and the ignored `repeat_stopping_a_capture_at_rest` stops a capture at rest 50 times in a row |
| Component | `tests/run_control.rs` (port filter) | `a_capture_with_a_port_skips_the_sessions_of_other_ports`: on a plan with an HTTP entry on TCP and a DNS entry on UDP, captures with the TCP server port, the UDP server port, a list of both, a range, port 9, and the names `client0` and `server0` keep only what the filter selects, and every file agrees with its `StopCaptureResult` in size, digest, and packet count. The unit tests of `src/portfilter.rs` cover the grammar, the refusals, the session start rule, IPv6, and the pool match |
| Component | `tests/run_control.rs` (download) | The fake controller refuses an unknown capture and plan, a running capture, an offset beyond the size, and bad transfer ids with the codes above. It then downloads a finished capture in chunks of 64 bytes, drops the call after a third of the file, and resumes at the offset that it holds with a new transfer id. The two parts join into the file, and the SHA-256 of the joined bytes equals the digest of `StopCaptureResult` and of both `end` messages. An offset equal to the size sends `open` and `end` only |
| Unit | `src/control.rs` | An update spans both registries and keeps entries that it does not name, every refusal changes nothing, and plan ids with a separator map to flat, distinct directories. A transfer reads from an offset, the agent serves one at a time, and the retention deletes an old file, spares a file with a transfer in flight and deletes it after the transfer, and handles the files of an earlier plan |
| Component | `tests/detect.rs`, `tests/redial.rs`, `tests/exit_codes.rs`, `make test-agt-redial` | A 5.4 kernel string gives an error that names `IP_LOCAL_PORT_RANGE`, and 6.3 and newer pass. The backoff doubles, restarts at 200 ms with jitter after an abort, and resets after a session that opened. Failed attempts end `serve` with `RedialLimit` at the limit, aborts alone reach the limit too, and the binary exits with 2 and 3 |
| Component | `tests/mtls.rs` | A fake enrollment endpoint and a fake controller over mutual TLS, both made with rcgen. The agent enrolls with a token from a file, which it deletes, registers with a certificate that names it, and renews at `renew_at` without a new session. The fake endpoint holds the renewal request until the test has read the state of the enrollment (AGT-15), because the agent renews on its own clock and a fixed delay raced the assertions on a slow runner. A pinned fingerprint replaces the CA file and a stored CA serves the next start. A new token file replaces a certificate. A pinned fingerprint is checked in the handshake: an endpoint of another CA, one that presents only its leaf, and one whose leaf does not chain to the pinned CA end the agent and never see a request. A controller that closes the first connection after its handshake is redialed, and one that closes two in a row ends the agent. A wrong pin, a refused token, a missing token, a controller of another CA, a certificate that the controller refuses, `UNAUTHENTICATED`, and a peer that does not speak TLS each end the agent with a permanent error, an unreachable controller does not, and the binary exits with code 2 and a TLS message |
| End to end | `tests/controller_e2e.sh FPS_CONTROLLER FPS_AGENT` | The real `fps-controller` mints a token with `fps-controller token`, the real agent enrolls with it over HTTPS and registers over mutual TLS, installs the example `http1` module and the first party `dns` module, and drives a loopback run over REST to `completed` with a passed verdict. A dns test with the `zone_file` module setting passes, and the same test without it fails. An agent that trusts another CA ends with exit code 2 before it spends its token, and after `fps-controller revoke` the running agent ends with exit code 2 and enrolls again with a new token |

A local run of the end to end script with debug builds completed its run with 148 succeeded `http1` sessions in three seconds at 40 sessions per second. A second run follows `contracts/examples/tests/dns_zone.yaml` with the first party `dns` module: its `zone_file` setting names a zone for `www.e2e.test` that the script adds to the module directory, the lookups ask for that name, and the run passes only when the agent applied the setting. The same test without the setting fails its criteria. The script installs the same module trees in the controller and in the agent directory, because the agent checks the tree digest of every module. The controller checks port locations against the agent capabilities, which leave out loopback, so the script names the first detected interface while the loopback pools carry the traffic.

### Limits

- A scenario with several flows runs over TCP only. A scenario with a UDP flow among several is refused at prepare, because the instance runner opens no datagram sockets (an SIP scenario with RTP needs a runtime package first).
- `per_worker` snapshots are not implemented. The agent logs a warning and sends aggregate snapshots.
- A run on the AF_XDP backend serves IPv4 or IPv6 pools (one family for both) with no DHCP on one lane (queue 0 of each port), and the plan has no field for the queue count. The assembly follows the selection, so an agent that selects AF_XDP never runs a kernel plan on kernel sockets under the name of AF_XDP, see [Workers on the datapath](#workers-on-the-datapath).
- A server pool that leases its addresses stays refused on AF_XDP, because the clients compute the addresses of the servers from its prefix and a server listens on an address that it needs before the run starts. A client pool that leases runs, see [DHCP client pool](#dhcp-client-pool). The virtual source pool of that design is known debt, see there.
- The agent does not bind ports during `prepare`. The workers bind their sockets, and the AF_XDP backend binds its queues, when the run starts.
- The redial limit counts time and not attempts, and a dial that hangs for its five second connect timeout can overshoot it by that much.
- The agent renews with the key that it enrolled with, and it never rotates the key. A new key needs a cert and key pair that one rename switches.
- A fingerprint without a CA file needs a controller that presents its CA in the chain of the enrollment endpoint (CTL-31), see [Trust](#trust).
- Filters (pcap-filter expressions) and snap lengths are refused. A port is accepted since AGT-12, see [Port filter](#port-filter), and a capture through `POST /v1/runs/{id}/captures` runs against the real agent.

## DHCP client pool

A client pool with `dhcp4` runs on the AF_XDP backend only (AGT-23, bug #708). The agent sets `DatapathConfig::dhcp` with the seed of the run, and `start_backend` waits for the lease phase of the datapath (TRN-37, `Datapath::wait_leases`) before it returns, so no worker starts until every host holds an address. When the phase ends at its timeout (60 seconds) the start fails with `ERROR_CODE_FAILED_PRECONDITION` and the error of the datapath, which names `dhcp4`, the pool, and the bound count of each lane. `layout` accepts a leasing client pool and refuses a leasing server pool. The route and the neighbor table of the arm follow the leases inside the datapath, so the agent builds none.

The leases exist only after the datapath started, so `assemble` can give the workers no address. A client pool that leases gets a virtual static pool in 240.0.0.0/4 (`assemble::virtual_pool`), which only encodes the host index that the selector picked, and the runtime turns the index into a source as it does for any pool. `DatapathTransport` holds a `LeaseMap` exactly when the client pool leases, and `connect` and `connect_datagram` replace the source by the address that the host holds on the live lease board (`LeaseMonitor::boards`, bug #724), read at each connect, so a renewal onto another address is followed. The mapping follows from the pool and never from a test of the address. A host without a lease fails its session before a frame is sent, with an error that names `dhcp4`, the pool, and the host index. The virtual address reaches no frame, capture, report, label, or error text. Class E is never leased, so a source that missed the mapping fails closed, where a prefix that a lab leases from (100.64.0.0/10) would connect from the address of another host. A pool with more hosts than the prefix holds (268 million) is refused at `assemble` with an error that names `dhcp4`.

The capture filter of a port whose pool leases reads the same live boards, which the session hands to it after the backend started (`portfilter::LeaseCell`). It keeps a session when an address of the session is leased at that time, and keeps none before the boards are set.

Known debt: the virtual pool encodes a host index as an address because `SourceHosts` and the transport trait live in `engine/fps-runtime/`, which AGT-23 does not own. A source that is a host index would remove it.

`tests/afxdp_dhcp.rs` runs `contracts/examples/tests/dhcp_clients.yaml` through a forced AF_XDP agent in two namespaces with a DHCP server in the router namespace (200 clients, phases shortened, objective lowered). It checks that no session fails, that the last lease came before the first session, and that every client address that the server side saw is a leased one and none lies in 240.0.0.0/4.
