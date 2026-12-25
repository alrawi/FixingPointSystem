## [2026-12-25] ingest | CTL-62 The compiler puts clients and servers on different agents

For each mix entry of an `app_sim` test whose client port and server port share no agent, each client agent now gets the server pool as a slice of count 0 (CON-41). [Controller](../Controller.md) has a new section, Clients and servers on different agents, with what a user writes, what each agent gets, and the refusals.

## Shared page notes

- [Implementation Plan](../Implementation-Plan.md) and [Testing](../Testing.md): none.
- Contract question: `Capabilities` does not say that a backend was forced, so the refusal of a forced AF_XDP agent happens at Prepare and not at compile time.
- Plan rule 3 (weights sum to 1) does not hold for an agent that takes no part in a mix entry, in v1.0.0 too.
