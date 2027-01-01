# Contracts changelog

## Contracts of v1.3 (2027-01-01)

The versions of v1.3 are the REST API 0.23.0, the agent protocol 0.2.17, and the scenario contract v0.7. The test configuration v0.5, the module manifest v0.5, and the metric catalog 0.11.0 are those of v1.2. Every change is additive. Outside of the contracts, a test with an unknown `os_profile` is refused on the kernel backend now.

- bug-1046: Protocol 0.2.14 and REST 0.21.0 add `max_session_bytes` to a capture request, up to 32 MiB for each session.
- CON-43: Scenario contract v0.7 makes `server_name` a template and adds `pick(list)` and `session.server_ip`. An agent that reports `engine_api` 0.2.15 or later runs such a scenario, and the controller refuses the test with an older one.
- CON-44: Scenario contract v0.7 adds the action `assert`, which fails a session whose answer is not the expected one.
- CON-45: Protocol 0.2.16 and REST 0.22.0 say what the first failed sessions saw, in `AgentRun.failure_samples`.
- CON-46: Protocol 0.2.17 and REST 0.23.0 let an agent run a module from the manifest that the controller sends with the plan.

## Contracts of v1.2 (2026-12-27)

The versions of v1.2 are the REST API 0.20.0, the agent protocol 0.2.13, and the metric catalog 0.11.0. The test configuration v0.5, the module manifest v0.5, and the scenario contract v0.6 are those of v1.1.1. Every change is additive. Some tests that passed fail now, see CON-760 and bug-1038.

- bug-986: Protocol 0.2.12 and REST 0.17.0 say how many sessions a capture cut, and at which size.
- CON-760: Catalog 0.10.0 adds the reason `resource_limit` and two counters of the sessions that an agent kept from running. The controller fails a run that has any.
- BUG-1036: Catalog 0.11.0 redefines `sessions.response_time`, `transactions.attempted`, and `transactions.succeeded`, which the client side of an agent now records. No recorded data exists under the old definitions.
- UI-1036: REST 0.18.0 adds the requests, the answers, and the response time at p50, p90, and p99 to `RunSummary`.
- bug-1038: REST 0.19.0 adds `Run.warmup_excluded_s`. The controller leaves the warm up out of the results and refuses one that is as long as the load.
- bug-1024: Protocol 0.2.13 says why a capture ended and counts the sessions that it lost to its memory limit and to the size of its ring. The port filter acts when a session begins.
- bug-1023: REST 0.20.0 carries the same in `CaptureFile`, and `RunReport.captures`.

## Contracts of v1.1.1 (2026-12-26)

The versions of v1.1.1 are the REST API 0.16.0, the agent protocol 0.2.11, the test configuration v0.5, and the metric catalog 0.9.0. The module manifest v0.5 and the scenario contract v0.6 are those of v1. Every change is additive.

- BUG-943: REST 0.16.0 gives the version of the agent program of each agent of a run.
- BUG-1007: Test configuration v0.5 and protocol 0.2.11 add `load.drain_s`, the time that open sessions have to finish after the load.
- BUG-1013: Catalog 0.9.0 says who records each metric. The controller derives `sessions.rate` and `throughput.bps`.

## Contracts of v1.1 (2026-12-25)

The versions of v1.1 are the REST API 0.15.0 and the agent protocol 0.2.10. The metric catalog 0.8.0, the module manifest v0.5, the test configuration v0.4, and the scenario contract v0.6 are those of v1. CON-38 changes how a stored value reads, and the other changes are additive. The protocol version 0.2.9 was never released.

- CON-38: A `set` result is a number or a boolean only when that value renders back to the same bytes, and `expect.pattern` is literal text. No version changes.
- CON-41: Protocol 0.2.9 gives a server slice of `count` 0 a meaning, a pool that other agents serve, and the plan checker accepts a plan with servers only and no rate. No field changes.
- CON-42: REST 0.15.0 gives the role of each agent of a run, and the number of sessions that arrived at the servers and that finished there.
- MOD-33: White space around a stored integer does not matter where a count or an `int` argument is asked for. No version changes.
- bug-1006: Protocol 0.2.10 gives a client slice of `count` 0 a meaning, a pool whose clients dial the servers of this agent. No field changes.

## Contracts of v1 (2026-12-24)

The versions of v1 are the REST API 0.14.0, the agent protocol 0.2.8, the metric catalog 0.8.0, the module manifest v0.5, the test configuration v0.4, and the scenario contract v0.6. Each line names the entry in `changes/` that says more.

- CON-20: REST 0.8.0 documents the events of the metric stream, catalog 0.4.0 adds the label `source`, and manifest v0.4 adds three provenance fields.
- CON-21: REST 0.9.0 adds scenario totals, the filter of a criterion result, and the `metric` and `labels` of a realism result to the run report.
- CON-22: REST 0.10.0 adds `attachRealismReport` and `Agent.reserved_by`, and documents the refusals of `reserveAgent`.
- CON-23: Catalog 0.5.0 adds the metrics of every check kind of the realism report.
- CON-24: Protocol 0.2.4 and REST 0.11.0 split the dropped sessions of a capture into overflow, oversize, and cut at stop.
- CON-25: Catalog 0.6.0 adds the check kind `messages`.
- CON-26: REST 0.12.0 documents the 409 of a capture download without scope run while the capture runs.
- CON-27: Catalog 0.7.0 adds the check kind `host_identity`.
- CON-28: Catalog 0.8.0 adds the packet gap values of the label `property`.
- CON-30: Manifest v0.5 makes the `extension.wasm` path a constant, and the validator applies the module rules of the registry.
- CON-31: A session is one run of the entry flow of a scenario, and its other flows add bytes to it. No version changes.
- CON-32: Protocol 0.2.5 and REST 0.13.0 add the kernel release, the selected backend, and the XDP mode of an agent.
- CON-33: The example tests pair with the example modules, and a new example runs the first party http1 module. No version changes.
- CON-34: Test configuration v0.4 and protocol 0.2.6 add DHCP addresses for a client host pool.
- CON-35: Protocol 0.2.7 and REST 0.14.0 report the backend that ran a plan and the XDP mode that each port bound.
- CON-36: The DHCP example names one port for each arm. No version changes.
- CON-37: Protocol 0.2.8 adds `Plan.agent_index`, so the agents of a run draw different streams.
- bug-692: No two mix entries of the example tests use one server port, and the validator checks it. No version changes.
- bug-881: Plan rule 6 says that concurrency ramps of equal shares are in step. No version changes.
- bug-888: Plan rule 3 says what an empty pool name of a mix entry means. No version changes.

## Scenario contract 0.6, test configuration 0.3, and metric catalog 0.3.0 (2026-11-10)

Contract gaps that CAP-02 and RLM-06 found (CON-19). All changes are additive. See `changes/CON-19.md`.

- Scenario contract v0.6 adds the core template functions `int_bytes(value, width, endianness)`, an unsigned integer as 1 to 8 bytes in big or little endian order, and `now(format)`, the wall clock as `http_date`, `epoch_s`, or `epoch_ms`. Neither draws from the seeded generator. `now` is not a function of the seed, so a golden test or a replay that needs equal bytes pins the clock, and the length of its output is fixed.
- The scenario contract states the rule for variables across `after`: a flow sees the variables that the flows before it bound, on the same role. The two roles share no variables during a run.
- Test configuration v0.3 adds the optional `arrival` and `size` distributions to `profile` and to each mix entry, with the distributions `constant`, `exponential`, `uniform`, `lognormal`, and `pareto`. They are declarations that the realism check follows, and they add no command for agents.
- Metric catalog 0.3.0 documents the value `all` of the label `application` and adds the value `both` to the label `property`, for the KS metrics. The module name `all` is reserved.
- The embedded copies in the controller are refreshed, and `ui/src/api/schema.d.ts` is regenerated.

## Scenario contract 0.5 (2026-11-10)

The `transport` keyword is sugar for a leading `tls_upgrade` (CON-18). The change is additive for every scenario that a loader ever accepted. See `changes/CON-18.md`.

- The flow keyword `transport` takes `module: tls` (the only value), a required `profile`, and an optional `server_name`. It stands for a `tls_upgrade` right after the opener of each side, the client role on the client side and the server role on the server side. It composes with explicit `tls_upgrade` actions, and the validator reports it in a UDP flow as an error.
- `fps-flow` desugars the keyword in `Scenario::load` and no longer answers `unsupported: a transport module`. The embedded schema copy of the controller is refreshed.

## Scenario contract 0.4 (2026-11-09)

The `tls_upgrade` action (CON-17). The change is additive. See `changes/CON-17.md`.

- The scenario schema adds the action `tls_upgrade` (`profile`, and optional `role` and `server_name`), which wraps the transport of a running session in TLS in place, so STARTTLS is expressible. The validator reports `tls_upgrade` in a UDP flow as an error.

## Controller API 0.7.0 (2026-11-09)

Controller version, configuration listing, and a REST breaking check (CON-16). All changes are additive. See `changes/CON-16.md`.

- OpenAPI 0.7.0 adds the optional `Capabilities.controller_version` and `listConfigs` (`GET /configs`, paged like `listRuns`).
- The comment of `MixEntry.weight` in the agent protocol says session share. The protocol stays at 0.2.3, because only a comment changed.
- The workflow `openapi-breaking.yml` runs oasdiff on the OpenAPI documents and fails on a breaking change. `tools/contracts/test_openapi_breaking.py` checks it against a deliberately breaking fixture.

## Controller API 0.6.0 and agent protocol 0.2.3 (2026-11-09)

Capture and criteria gaps (CON-15). All changes are additive. See `changes/CON-15.md`.

- OpenAPI 0.6.0 adds `stopCapture` (`POST /runs/{id}/captures/{capture_id}:stop`), which ends a capture without downloading it, and the optional `Capture.files` (schema `CaptureFile`), which names the agent that produced each capture file. `port` of `startCapture` stays required.
- Agent protocol 0.2.3 adds `StartCaptureCommand.export_tls_keys` (8) and `Criterion.labels` (4), a label filter such as `side: server`.
- The example test `dns_zone.yaml` uses the first party scenario `dns/lookup_a`.

## 0.2.0 (2026-11-02)

Scenario contract v0.2 (CON-04).

- The template grammar adds module function calls with keyword arguments, such as `dns.query(name=vars.host, qtype='A')`, nested calls as arguments, float and boolean literals, and core functions with keyword arguments. Every v0.1 template keeps its meaning.
- The reference `last` holds the bytes that the previous `expect` of the same side consumed. A template may use it only after an `expect` that always runs earlier on that side.
- Datagram rules for `expect` on UDP. One `expect` reads exactly one datagram, the stop rule checks that datagram, and the new field `max_datagram` (1 to 65,507 bytes, default 65,507) bounds its size. A longer datagram fails the session.
- The module manifest adds `functions`, the template function catalog with typed parameters and defaults. It must equal the catalog that the extension returns, and the validator checks every module call against it without running extension code.
- Template values and parameters carry the types of the extension `value-type` enum, and the validator checks argument types.
- The example modules declare `engine_api: ">=0.2, <0.3"` and their function catalogs. `dns` adds the scenario `resolve`, which uses `dns.query`, `dns.answer_ip(last)`, and `dns.response(last, ...)`, and `http1` adds the scenario `web_page`, which builds its messages with `http1.request` and `http1.response`. The v0.1 examples stay unchanged, because spikes S1 and S4 and the example plan read them. The example plan uses engine API 0.2.0 and the new module digests.
- The reserved action `raw` is unchanged.

## Extension interface 0.1.0 (2026-11-02)

- First draft of the WIT package `fps:extension@0.1.0` in `extension/fps-extension.wit`. The world `extension` exports the hooks `on-open`, `on-data`, `on-timer`, `on-close`, and `render`, and a catalog of template functions with typed parameters. It imports the engine calls `send`, `set-timer`, `cancel-timer`, `log`, `random-u64`, and `random-bytes`.
- `extension/README.md` defines the session lifecycle, the engine calls allowed in each hook, and the mapping from WIT types to the Rust traits that native extensions implement (decision record 0010, proposed).

## 0.1.1 (2026-11-02)

- Added the metric catalog `metrics/catalog.yaml` (catalog 0.1.0) and its schema `metrics/catalog.schema.json`. The catalog names 48 metrics across the application, scenario, flow action, transport, and port and host levels (CON-02).
- OpenAPI 0.1.1 names the catalog metric of every `RunSummary` property through the `x-fps-metric` keyword and points criteria and metric sample values at the catalog. No field was added, removed, or renamed.
- The validator rejects metric names in test criteria and in `x-fps-metric` annotations that the catalog does not define, and checks the catalog itself.

## Unreleased

- Agent control protocol 0.1.0 in `proto/fps/agent/v1/agent.proto` with `AgentService` (Register, Heartbeat, Prepare, Start, Stop, StreamCounters), the `Plan` message, and `Capabilities` (CON-01).
- buf module configuration in `proto/buf.yaml` with the STANDARD and COMMENTS lint categories and FILE breaking rules.
- Example agent plan `http_dns_smoke` in the canonical JSON mapping, and the plan checker `tools/contracts/check_plans.py`.

## 0.1.0 (2026-11-02)

- First draft of the controller OpenAPI document, the module manifest schema, the scenario schema, and the test configuration schema.
- Example modules `http1` and `dns`, and example tests `enterprise_mix_10g` and `http_smoke`.
