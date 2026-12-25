# CON-42 The role of an agent and the sessions that reached the servers

Contract. Controller OpenAPI document `contracts/openapi/fps-api-v1.yaml`. The vetting agent approved it under decision D13 on 2026-12-25, as an additive change, for the test on two machines of version 1.1 (#947, #971).

Problem. With the clients on one agent and the servers on another, the first question is whether the traffic arrived. The JSON of a run holds only client side totals, and `fps report --format text` is made from that JSON. Three readers need the answer, the text report, `fps preflight` and the web UI, and each of them would have to choose a counter.

## What changes

| Property | Meaning |
|---|---|
| `AgentRun.role` | `clients`, `servers` or `both`. The controller takes it from the plan. An agent that fails before its first heartbeat with `run_backend` has no entry, and so no role |
| `RunSummary.server_sessions_arrived` | `sessions.attempted` with `side: server` |
| `RunSummary.server_sessions_finished` | `sessions.succeeded` with `side: server` |

## Why these counters

A server counts `sessions.attempted` when `accept` returns, after the TCP handshake, or at the first datagram, and it does so at once (`server_loop` in `engine/fps-runtime/src/worker.rs`). `sessions.established` is not used, because it is written only when a session ends. Two counters are needed: a firewall that lets the handshake pass and drops the data gives 100 arrived and 0 finished, and one that drops everything gives 0 and 0. So the controller sends 0, and does not leave the property out, when an agent runs servers and has no series yet.

Connections that wait in the listen backlog when the run stops are never counted. A connection of another program to a server port counts.

The properties are flat, because every property of `RunSummary` names its catalog metric. `sessions_attempted` is the number of sessions that were started, so there is no second property for it.

## Versions

OpenAPI moves from 0.14.0 to 0.15.0. Every other contract stays as it is.

## Compatibility

Three optional response properties, so nothing breaks. A controller older than 0.15.0 sends none of them, and a reader shows nothing then. Runs on one agent get `role: both` and both counters as well.

## Consumers

- **Controller (CTL-63).** `runs/rest.go`, the server side totals, and the HTML and CSV report.
- **CLI (CLI-07).** The text report and `fps preflight`.
- **Web UI (UI-11).** The run page.
