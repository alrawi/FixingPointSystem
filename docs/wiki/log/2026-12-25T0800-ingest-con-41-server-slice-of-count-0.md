## [2026-12-25] ingest | CON-41: A server slice of count 0 names a pool that other agents serve

Agent protocol 0.2.9 adds no field. A server `HostPoolSlice` of `count` 0 says that other agents serve the pool, and the clients of the plan dial the indices 0 to `pool_count` - 1 (plan rule 5 of `contracts/README.md`). `check_plans.py` accepts it, and it accepts an `app_sim` plan with servers only and no rate, which was the shape of bug #910. The examples `split_client.json` and `split_server.json` are the two plans of one test.

One point was not in the design: the slice of count 0 must name a port, and the client plan binds no server port. Rule 5 now says that it names the port of the same plan through which the clients reach the hosts. CTL-62 writes it so.

`engine/fps-agent/tests/contract.rs` ties `ENGINE_API` to the header comment of `agent.proto`, so the test fails until the agent reports 0.2.9. AGT-39 changes that constant.

## Shared page notes

- [Contracts](Contracts.md), table of contracts: the row of `proto/fps/agent/v1/agent.proto` says "Agent control protocol 0.2.9, unreleased".
- [Contracts](Contracts.md), after the CON-37 text: "CON-41 moves the agent protocol from 0.2.8 to 0.2.9 with no new field. A server slice of count 0 names a pool that other agents serve (plan rule 5 of `contracts/README.md`), and the plan checker accepts a plan with servers only and no rate (bug #910). `contracts/changes/CON-41.md` lists the consumers."
