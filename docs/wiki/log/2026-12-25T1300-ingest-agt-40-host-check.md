## [2026-12-25] ingest | AGT-40 The agent says which address or route is missing before a run

On the kernel backend, `prepare` and `fps-agent run` look up the addresses of the own pools and the routes to pools on other agents, and fail with the causes and the commands that repair them. [Agent](../Agent.md#the-check-of-the-host) has the table. `tests/netns_check.sh` runs in `agt.yml`, job `standalone-netns`.

### Shared page notes

- `Operations.md`, where a test on two machines is described, add: "Each agent checks the addresses and routes of its machine before a run and names the command that repairs them ([Agent](Agent.md#the-check-of-the-host)). It changes nothing on the host. The commands last until the next boot."

### Findings

- The plan of a server only agent holds no client pool, so its way back to the clients is not checked. `fps preflight` (CLI-07) can tell this case from a blocked path: requests arrive and answers do not.
