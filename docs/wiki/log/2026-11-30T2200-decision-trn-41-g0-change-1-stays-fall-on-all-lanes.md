## [2026-11-30] decision | TRN-41 G0: change 1 stays, the fall shows on all eight lanes in one second, PR #792 merges after a README fix

Vetted by Fable 5.2 under D13. The vetting read:
- the agent logs and snapshots of `guest-2026-11-30-g0/`, with the figures recomputed;
- `Shared::lock` at 108ca706 and at 6307026c;
- the callers of the address calls.

**Change 1 stays, and round 4 proceeds on main.**
- Over seconds 20 to 85 the summed lock wait rose by 21%, 5%, and 22%, and the contended calls fell by 14 to 18%.
- Both commits measure the wait with the same code.
- The client session is 8 to 16% shorter at the mean and 2 to 11% at the 99th percentile.
- The hub uses 0.04 s less CPU.
- No figure of the acceptance is worse.

**The summed lock wait is no bar.**
- The hub is blocked as long as before (0.65 s).
- The workers get a session earlier and park more often: 1.41 time slices of a server worker for a session, against 1.23.
- A task that the lane wakes inside a pass meets a pass.
- A change is judged by the hold of the pass, the client session duration, the completed rate, and the falls.

**The fall at 100,000 (run 4, second 30) is on all eight stacks at once, and nothing rises before it.**
- The longest wait of a pass for its own lock is 3.2 to 4.5 ms on every lane. No passing second shows that on more than two lanes.
- After the fall the lanes hold the locks less, and the hub waits 100 to 170 microseconds for each contended accept.
- One second does not order the hub and the queue.

**Plan.**
- The A/B of every change reports the session duration and the time slices for a session.
- A run that fell is read before its fall.
- After round 4, one commit records the time of the first long event of each kind, and 18 runs at 100,000 follow.
- The hub remedy is chosen with the figures of round 4: an accept without the stack lock, or a hub runtime per lane.

**PR #792 merges after one README commit.** The README commit:
- reads pair 2 before second 88;
- adds the session duration and time slice rows;
- adds the sentence on all eight lanes;
- notes that the round 3 README's drift reading is in part change 1.
