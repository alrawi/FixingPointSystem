## [2026-12-23] ingest | BUG-807: a dropped listen call on the datapath keeps its queued sessions

`datapath_run` was flaky under CPU load because the product lost sessions. On AF_XDP the data port of an instance dropped its listener while the lane had queued more connections for it, and they were dropped with it, so a server flow waited until its open timeout (`connect_timeout`). The transport of the agent now parks them for the next call, with the time of their arrival and within `PENDING_MAX` ([Agent](../Agent.md)). The kernel backend still resets the backlog of a listener that closes.

## Shared page notes

[Module-Development](../Module-Development.md), "Watch out for", under "Listeners, ports, and spawned flows", for the coordinator to add:

**A spawned flow on the kernel backend whose listener closes too early.** You see a server flow that fails with `connect_timeout` on a loaded machine, while the client of that connection had connected. The data port closes its listener as soon as no flow waits on it, and Linux resets every connection that is still in the backlog of that listener, also one that belongs to a flow which binds a moment later. On AF_XDP the agent keeps these connections since bug #807; on the kernel backend it does not. Spawn every accepting flow before the peer dials, for example by sending the message that starts the dialing after the spawns (BUG-807).
