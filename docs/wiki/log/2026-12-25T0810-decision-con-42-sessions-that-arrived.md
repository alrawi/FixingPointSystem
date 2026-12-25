## [2026-12-25] decision | The controller says how many sessions reached the servers

The design of the test on two machines said that no REST property is needed, because the series are in the JSON. That was wrong: the text report is made by the CLI from the JSON of a run, and three readers would each have to choose a counter. The vetting agent approved CON-42 under D13: `AgentRun.role`, `RunSummary.server_sessions_arrived` and `RunSummary.server_sessions_finished`, REST 0.15.0, all optional. [Contracts](../Contracts.md#the-role-of-an-agent-and-the-sessions-that-reached-the-servers) says how to read the two numbers.

## Shared page notes

none
