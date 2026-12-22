## [2026-12-22] decision | TRN-45: H restated as 248,018 after TRN-46; the levels as the same shares; concurrency 484,000; bug #840 closed

Vetted by the vetting agent under D13. PR #848 merged, so the plan change that TRN-45 and TRN-46 name applies before the session of TRN-45.

- Bug #840 is closed: the hold half (204,974 held in three runs of 120 s and one of 600 s) and the concurrency half (484,000 passed three of three with `hub_reset_queue_full` 0) hold, as clauses (3) and (4) of TRN-46 read them on 2026-12-21. Main has the engine sources of the head that was measured.
- H of TRN-45 is 248,018, the H' of TRN-46: `2b411f30` held it in three runs of 120 s and one of 600 s with 0 failed. It is the highest level that session ran, not a limit.
- Levels, the same shares rounded to 100: 5,000; 24,800, 62,000, 82,700 and 99,200 (10, 25, a third and 40%); 124,000 and 186,000 (50 and 75%); the ladder 210,800 and 229,400 (85 and 92.5%); the top rung 248,018; the discarded run at 124,000. Concurrency is 484,000 in place of 440,000. No bar, round count or duration changes.
- The trade of 2026-12-16 stands as written at the four levels of clause (2), and clause (3) has no trade. The owner's acceptance of 2026-12-22 is for TRN-46 only and adds nothing to TRN-45.
- At 248,018 the client started 100.0% of the planned sessions in all four runs and the link carried 2.2 million frames a second over both directions, so neither bounds the level. The guest was 94.3 to 95.2% busy there, and slack 1 cost 0.8 to 1.1 vCPU of lane CPU at the levels of TRN-44. A fall or an offer bound run of B at a rung is a miss as written, and the results state the busy share and the lane CPU at the three upper rungs.
- The session of TRN-45 runs before the first reading of bug #857. That reading runs three fixed heads and changes nothing on main; its plan line is written after TRN-45 is read and names the slack of each arm.
