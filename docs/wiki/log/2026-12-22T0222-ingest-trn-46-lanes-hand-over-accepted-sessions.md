## [2026-12-22] ingest | TRN-46: the lanes hand their accepted sessions to the listen call; results of the lanes 8 test and of both sessions; the Agent and Transport pages

The thread of a lane now hands each accepted session to the queue of the call that holds its host, and a session whose call queue is full waits in the accept queue of its lane in place of a reset. No TCP session passes through the hub thread. This is the fix of bug #840.

- Results: `engine/fps-datapath/results/trn46/` has the lanes 8 host test of 2026-12-20, the session of 2026-12-20 (head `9de2203b`, returned) and the session of 2026-12-21 (head `2b411f30`). Each has the README, the raw files that the plan names, both SHA256SUMS lists and the hash of its archive. `extract.py` recomputes clause (1). Every published file equals its original but for the removed MAC addresses, which was checked on the guest for all 2,135 files.
- The archives are not in the repository and not published. They are on the guest and in one copy on the owner's laptop.
- Pages: the Agent page says what a full call queue does and names `accept_handed` and `accept_full`. The Transport page has the held rate, the held sessions and the latency cost, with the date of the owner's acceptance.
- Open: the cause of the higher client p99 at 93,200 and 139,800 has its own bug, 2,000,000 held sessions is bug #850, and the return after a fall is bug #815.
