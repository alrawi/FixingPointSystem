## [2027-01-01] ingest | The flow keyword `transport` is for a flow without a server side

- The contract said that `transport` applies one profile to both sides of a flow, and the agent has no profile name for both roles, so it refused every such flow (#996). The contract and the schema now say so and name `tls_upgrade` on each side (CON-47). Nothing that ran before changes.
- A test fails when a profile name serves both roles, because the text is wrong from then on.
- Updated [Contracts](../Contracts.md), [Engine](../Engine.md), [Modules](../Modules.md), and [Module Development](../Module-Development.md).
