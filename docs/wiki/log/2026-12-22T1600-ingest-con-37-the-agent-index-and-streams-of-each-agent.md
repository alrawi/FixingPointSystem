## [2026-12-22] ingest | CON-37 the plan carries the index of an agent, and each agent draws its own streams

CON-37 (issue #882) adds `Plan.agent_index` (field 19, agent protocol 0.2.8). The agent part of bug #875 ships in the same pull request: `Plan::agent_seed` derives the seed of every generator of the agent from the run seed and the index, and the TLS authority of the run stays on the run seed. Index 0 leaves every stream as it was. The bug stays open until CTL-56 sets the index and QA-16 proves that the agents do not send in step.

### Shared page notes

- none
