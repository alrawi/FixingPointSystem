## [2026-12-25] ingest | UI-11 the starter offers a test on two machines

The new configuration page offers One machine or Two machines when two agents can take a side, writes the two locations with pools from 198.18.0.0/15, and lists the routes that each machine needs. The run view shows the role of each agent and, for a test on two machines, how many sessions arrived at the servers. The Web UI page describes both.

## Shared page notes

none

The check of the controller names an agent that is too old since CTL-63, so the page judges no version. `fps-fakeagent` reports `engine_api` 0.2.9 and takes `-engine-api` for an older one. Agents that selected AF_XDP can take a side of a test on two machines.

## Findings for the coordinator

- The line about arrived sessions shows when one agent of a run has the role `clients` and another `servers`. A run in which every agent is `both` through opposite entries shows none.
