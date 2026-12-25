## [2026-12-25] ingest | AGT-39 The agent runs a plan whose servers are on another agent

The agent dials the whole pool of a server slice of `count` 0, keeps a server only agent until the stop command (at most 35 s after the load without one), keeps the servers of an agent of both directions until the remote sessions ended, refuses such plans on AF_XDP, and judges no criterion of the client side where it has only servers. [Agent](../Agent.md#clients-and-servers-on-different-agents) describes it. `tests/netns_split.sh` runs the two examples of CON-41 on two network namespaces, and a test in both directions. CI runs it in `agt.yml`, job `standalone-netns`.

### Findings

- `Plan::check` of the agent does not apply plan rule 5 to a slice of `count` 0.
