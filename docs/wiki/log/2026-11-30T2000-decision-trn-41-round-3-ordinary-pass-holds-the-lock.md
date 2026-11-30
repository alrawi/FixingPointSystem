## [2026-11-30] decision | TRN-41 round 3 merges, the ordinary lane pass holds the stack lock, round 4 takes the link out of the lock, no AGT package yet

Vetted by Fable 5.2 under D13. The vetting read:
- wp/TRN-41-r3 at 90096002 (PR #790);
- the stack second and stack lock lane lines of `guest-2026-11-30-r3/` and `guest-2026-11-30-spin32/` (figures recomputed);
- `perf-by-thread.txt` of 2026-11-30;
- the lock, pump, accept, and listen paths.

**PR #790 merges after one fix commit, with CI green.**
- The fixes:
  - the stale handoff and Transport text;
  - the README: wait per contended call, the baseline of another session, the cost of the counters;
  - the bucket doc;
  - the 30 ms margin of the lock test;
  - a test and the Agent page for the `lk_*` lines.
- The addresses after a freed connection are accepted: abort still gives NotConnected.

**The holder is the ordinary lane pass.**
- Busy passes hold each stack 0.44 s a second (382,000 holds, 9.1 us).
- The hub waits 0.70 of its 0.85 busy seconds, the same at every lane, 15 us per contended accept.
- The longest wait of a second is 1% of it, and spin 32 removes the long passes and not the wait.

**The hold is no single part.**
- The kernel send is about a sixth of it.
- The clock reads and the UDP outbox (35% of the process) are the cost of empty passes, and they are not in the hold.
- Run queue wait is about 10 us per time slice, the price of a wake up.

**Round 4: TRN-41, two commits, each A/B against its parent in one session.**
1. The send outside the lock. Expected: hold 3.48 to 2.8–3.0 s, app waits 5.87 to 4.0–4.7 s.
2. The receive outside the lock, and no lock on an empty pass. Expected: app waits 3.0 s or less, hub busy 0.60 or less, throughput within 3%.

**No AGT package now.**
- A hub runtime per lane is planned if the hub is still busy 0.60 s or more after round 4, or if a fall shows its accept wait rising first.
- The lane owned stack, the empty pass cost, the spin default, and the SYN timeout follow, in that order.

**Guest jobs now.**
- Six runs of 60 s at 100,000 at the merged head, to catch a fall with the lock lines.
- An interleaved A/B of 108ca706 against 6307026c. With no flag the lock wait rose from 4.9 to 6.3–7.0 s between sessions, while the spin 32 pair is flat.
