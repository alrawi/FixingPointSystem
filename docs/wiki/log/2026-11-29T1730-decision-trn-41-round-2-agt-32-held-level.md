## [2026-11-29] decision | TRN-41 round 2: the package continues, AGT-32 carries the agent figures, a held level has no overload event

Vetted by Fable 5.2 under D13. The vetting read:
- wp/TRN-41 at f75d37d6 (local, not pushed, no CI);
- the files of `engine/fps-datapath/results/trn41/guest-2026-11-29b/`;
- the accept path in `engine/fps-agent/src/transport.rs` and `engine/fps-tcp-own/src/lib.rs`.

**TRN-41 continues and is not split.**
- Rounds 1 and 2 change no behavior. They merge as PR #777 with `Refs #774` once f75d37d6 is pushed and CI is green.
- Acceptance item 2 is not met at f52d1fe2: repeat 3 passed the bar with an overload event in it.

**AGT-32 (new) carries the agent side.**
- It adds:
  - every stack second line;
  - the passes;
  - the thread times of the hub and the workers;
  - hub counters with lag and busy time;
  - flags for the lane and stack settings.
- It changes no default. TRN-41 and TRN-31 depend on it.
- A change of behavior in the agent is planned only when its figures name the thread.

**What round 2 shows.**
- The queue formed before the hub thread: 27,402 in the stacks, 4,462 resets after it. A stalled worker alone does not give that picture.
- The hub takes a stack lock three times per accepted session.
- Why it fell behind is open, and the perf split is missing.

**Rule C, session rate.**
- A level is held when three runs of 120 s and one of 600 s at it pass with no overload event, for both backends, with no agent flag. An overload event is three seconds in a row below 90% of the offered rate.
- One run of 120 s passes a level with the event rate of f52d1fe2 in about 88 of 100 tries.
- The 0.90 threshold and the mixed cases stand, and no question goes to the owner.

**TRN now, each change alone, in this order:**
1. The addresses of a session without the stack lock.
2. `spin_passes` 32.
3. A SYN timeout of 1 s, with the accept stall model as its test.

The `sendto` outside the lock waits for the perf split.

**Guest job now at f52d1fe2, no code change:**
- 60 s at 94,868 and at 100,000 with the thread sampler;
- the perf split at 90,000 under sudo.
