# CON-41 A server slice of count 0 names a pool that other agents serve

Contract. Agent control protocol `proto/fps/agent/v1/agent.proto` (comments only) and plan rule 5 of `contracts/README.md`, with the plan checker `tools/contracts/check_plans.py`. The change is issue #969. The owner took the capability into version 1.1 on 2026-12-25, and it was designed under decision D13 (`docs/wiki/log/2026-12-25T0700-decision-test-on-two-machines.md`).

Problem. A plan could not describe a test with the clients on one agent and the servers on another. The clients need the prefix and the size of the server pool, and a slice needed a `count` of at least 1 (bug #904). The checker also refused the plan of an agent that only runs servers (bug #910), which the agent runs on the kernel backend.

## Versions

The agent protocol moves from 0.2.8 to 0.2.9. No field, message, command, or number changes. It takes a patch number, because the controller admits agents by the major and minor part of `Capabilities.engine_api`. The test configuration and every other contract stay as they are.

## What changes

| Place | Change |
|---|---|
| Plan rule 5 and `HostPoolSlice.count` | A server slice of `count` 0: the hosts of the pool run on other agents, and the clients of the plan dial the indices 0 to `pool_count` - 1. `offset` is 0, `pool_count` is greater than 0, and no worker has a host range in the pool. `port` names a port of the same plan, the one through which the clients reach the hosts |
| `check_plans.py` | Accepts that slice. Rejects `count` 0 on a client slice, with an `offset`, with a `pool_count` of 0, and with a worker range, and names the pool. Accepts an `app_sim` plan without a client pool slice when no worker has a rate and a server slice has hosts |
| `examples/plans/` | `split_client.json` (agent-a) and `split_server.json` (agent-b), the two plans of one test |

## Consumers

- **Compiler (CTL-62).** Writes the slice only for agents whose `engine_api` is 0.2.9 or later, and names a port of the client agent in it.
- **Agent (AGT-39).** Dials the whole pool of the slice, and refuses the slice on AF_XDP. `ENGINE_API` is 0.2.9 already, because `engine/fps-agent/tests/contract.rs` ties it to the header comment of the proto file, so this change moved it, and AGT-39 brings the behaviour. Until then an agent refuses the slice at Prepare. `HostPool` of `fps-hosts` refuses a count of 0, so the agent builds the addresses of the pool from `pool_count`.
- **Controller.** The Go bindings in `controller/internal/agents/agentpb` differ in comments only and are regenerated with this change.

## Compatibility

Every plan that was valid stays valid and keeps its meaning. An agent below 0.2.9 never receives the new form, because the compiler checks `engine_api`.
