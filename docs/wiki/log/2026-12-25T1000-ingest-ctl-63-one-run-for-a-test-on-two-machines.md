## [2026-12-25] ingest | CTL-63 one run and one set of results for a test on two machines

Agents that only serve start half a start lead earlier and stop after the clients. The totals count each session once, and the reports say how many sessions arrived at the servers and finished there (CON-42). The clock limit is the setting `max_clock_offset`. [Controller](../Controller.md#the-run-of-a-split-test) describes it.

## Shared page notes

- AGT-39. A server side session must count `sessions.attempted` at accept or at the first datagram, as today, and every session counter keeps the label `side`. An agent with servers only gets its stop command after the clients have drained, or as soon as every client agent has finished, and it starts half a start lead (1 s) before the clients, so its load phases end that much earlier. Its lifetime after the end of the load must cover this second and the drain of the clients.
- CLI-07. The JSON carries `AgentRun.role`, `server_sessions_arrived`, and `server_sessions_finished`. The text report and the preflight read them. The conclusion sentences exist only in HTML and CSV. An `AgentRun` entry, and so a role, exists only after the first heartbeat with `run_backend`.
- QA-19. Everything dropped gives a run `failed` through its criterion with `degraded` false, 0 arrived and 0 finished. A dropped handshake differs from dropped data: the second gives arrived sessions and none finished. The clocks of network namespaces on one runner are equal, so `max_clock_offset` needs no change.
- UI-11. An agent that selected AF_XDP and ran the kernel backend because of a split is planned. The REST report has no flag for a split, so the run page should not call this difference a fault for a test on two machines.
