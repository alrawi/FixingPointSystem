## [2026-12-23] ingest | BUG-904: the compiler refuses a server port that leaves clients without a server pool

A test with the server port pinned to one agent and the client port spread compiled to a plan that the other agent refused: it had client rates and no slice of the server pool, from which the clients take the server addresses. `Compile` now fails with `ErrInvalidConfig` at the server port and names the port, the agent, the mix entry, and the pool ([Controller](../Controller.md)). No golden changed. Running clients and servers on different agents is part 2 of the decision on the issue and is not built.

## Shared page notes

none
