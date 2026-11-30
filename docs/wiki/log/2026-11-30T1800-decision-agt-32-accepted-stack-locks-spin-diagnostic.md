## [2026-11-30] decision | AGT-32 accepted, the fall at 100,000 names the stack locks and not a starved thread, spin_passes 32 as a diagnostic run before the TRN changes

Vetted by Fable 5.2 under D13. The vetting read:
- wp/AGT-32 at 1b7d4754 (PR #788);
- the stack second lines of all four runs in `engine/fps-agent/results/agt-32-guest-2026-11-30/`;
- the perf run in `engine/fps-datapath/results/trn41/guest-2026-11-30/`;
- the lock, pump, and accept paths.

**AGT-32 is accepted.**
- Three runs of 120 s at 90,000, with no flag.
- Lane CPU is within 0.5% of f52d1fe2.
- 11,028,574 sessions, none failed.
- One line a second.
- PR #788 merges when the results README names `a32-first.txt` and the handoff records the guest run, with CI green at that head.

**One second does not order the event.**
- At 100,000 nothing leaves its band from second 8 to second 40.
- In second 41 these move together:
  - the accept queue (23,340);
  - the hub lag (26 ms);
  - the full queue of a call (469 resets);
  - the slow lane passes (43 to 391).
- `first_mover.py` names second 33, because every steady second passes its thresholds.

**The hub and the server workers are blocked, not starved.**
- Hub CPU falls from 0.21 to 0.04 s a second, and its run queue wait from 0.28 to 0.20, while its runtime stays busy. So it is blocked about 0.7 s of every second, and the stack locks are where its tasks block.
- In steady state the hub is busy 0.84 s a second at 90,000 on 0.22 s of CPU.
- How the stack lock is used:
  - a lane takes its stack lock on each of 9.0 million passes a second;
  - 96% of those passes move nothing;
  - `pump` holds the lock until no work is left;
  - the lock is not fair.
- Hold against wait, and which lane, are not in the figures.

**100,000 fell as 90,000 fell.**
- No queue grew for 33 s.
- The run of 60 s at f52d1fe2 passed.
- The hub ran at about half rate before a SYN was dropped.
- 97,000 is an estimate from idle CPU, and the threads use 7.4 vCPUs at both levels.
- After the fall the system completes 25,000 to 48,000 a second, so it cannot return while the load lasts.

**Next.**
- The coordinator runs 90,000 three times for 120 s and 100,000 once for 60 s with `--agent-flag lane-spin-passes=32`. It is a diagnostic run, never compared or published.
- If the slow passes and the hub lag fall with the run queue waits, the long holds are a holder that lost its CPU, and the spin is the lever.
- If they stay, they are work under the lock, and a bound on the hold follows.
- TRN-41 then makes its first change alone: the addresses without the lock.

**Plan.**
- TRN-41 gets a summary paragraph and a wider lock deliverable: wait and hold by caller, lane, and second.
- No AGT package now. A hub runtime per lane waits for those figures. A line every tenth of a second is planned only if they do not name the holder.
- The SYN timeout of 1 s stays third.
