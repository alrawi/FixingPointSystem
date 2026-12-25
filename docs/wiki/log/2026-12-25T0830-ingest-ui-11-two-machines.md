## [2026-12-25] ingest | UI-11 the starter offers a test on two machines

The new configuration page offers One machine or Two machines when two agents can take a side, writes the two locations with pools from 198.18.0.0/15, and lists the routes that each machine needs. The run view shows the role of each agent and, for a test on two machines, how many sessions arrived at the servers. The Web UI page describes both.

## Shared page notes

none

## Findings for the coordinator

- The `Agent` of the REST API has no `engine_api`, so the UI cannot learn that an agent is too old. An additive contract change (`Agent.engine_api`) and one line in `controller/internal/agents/rest.go` would switch the message of the page on.
- The dry run of `validateConfig` builds its inventory without `engine_api` (`controller/internal/wiring/adapters.go`), so validation accepts a split test that `startRun` refuses for an old agent.
- `fps-fakeagent` reports `engine_api` 0.2.0 (`api.EngineAPIVersion`), so a run of a split test on two fake agents is refused.
