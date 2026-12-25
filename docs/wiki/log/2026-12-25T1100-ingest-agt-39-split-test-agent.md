## [2026-12-25] ingest | AGT-39 The agent runs a plan whose servers are on another agent

The agent dials the whole pool of a server slice of `count` 0, keeps a server only agent until the stop command (at most 35 s after the load without one), refuses such plans on AF_XDP, and judges no criterion of the client side where it has only servers. [Agent](../Agent.md#clients-and-servers-on-different-agents) describes it. `tests/netns_split.sh` runs the two examples of CON-41 on two network namespaces.

### Shared page notes

- `agt.yml`, job `standalone-netns`: add a step that runs `sudo engine/fps-agent/tests/netns_split.sh "$PWD/target/debug/fps-agent"` with the binary that the job builds for `netns_smoke.sh`, with a timeout of 5 minutes. The script takes about 75 s.

### Findings

- An agent that runs clients of one split entry and servers of another ends when its own clients end, and the server workers then drain for 2 s. Sessions that the remote clients still hold on it are reset. The controller's order of stops covers agents that only serve.
- `Plan::check` of the agent does not apply plan rule 5 to a slice of `count` 0.
