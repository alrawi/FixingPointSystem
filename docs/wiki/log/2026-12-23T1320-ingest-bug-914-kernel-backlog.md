## [2026-12-23] ingest | BUG-914: the data ports keep the backlog of a kernel listener that they close

On the kernel backend a data port closed its listener as soon as no instance waited, and Linux reset the connections in its backlog, among them the one of an instance that bound a moment later. The port now takes the queued sessions before the close (`StreamListener::try_accept`), holds at most 256 of them until 1.9 s after its last waiter left, and resets what nobody took. One window of one round trip of the path remains, and the UDP ports were not examined ([Engine](../Engine.md#data-ports-without-repeats-eng-26), [Agent](../Agent.md)).

## Shared page notes

[Module-Development](../Module-Development.md), "Watch out for": replace the entry "A spawned flow on the kernel backend whose listener closes too early" with this one, for the coordinator to do:

**A spawned flow whose peer dials as its listener closes.** You see a server flow that fails with `connect_timeout`, while the client of that connection had connected or saw a reset. A data port closes its listener as soon as no flow waits on it and nothing is queued. Connections that are queued then are kept for a flow that binds within 1.9 s (bug #914 on the kernel backend, #807 on AF_XDP). On the kernel backend a handshake that is half open at the close is still lost, a window of one round trip of the path, and UDP ports were not examined. On a long path, spawn every accepting flow before the peer dials, for example by sending the message that starts the dialing after the spawns (BUG-914).
