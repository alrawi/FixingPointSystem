## [2026-12-22] ingest | QA-14: the guest session. AF_XDP held 2,000,000 sessions in three of three rounds at the T1 opening rate

20 runs on fps-qa06, 09:39 to 09:56 UTC, agent of main `cf536857`, `bench/qa06` at `40272ee3`. Results, raw files and the script that reads them: `bench/qa06/results/2026-12-22-fps-qa06-concurrency/`.

- Bar (1): AF_XDP passed 484,000 and 1,000,000 three of three, `held_low` equal to the level, `hub_reset_queue_full` 0.
- Bar (2): the kernel backend passed 1,000,000 and 2,000,000 three of three, `held_low` equal to the level.
- Reading (4): AF_XDP passed 2,000,000 three of three, `held_low` 2,000,000, `hub_reset_queue_full` 0, no failed session.
- With the fixed ramp of before, in the same session, both backends failed the held reading (AF_XDP: 5.7086% of the sessions failed, `held_low` 743,017; kernel: `held_low` 849,983 with 4 failed sessions).
- 2,200,000 passed on both backends under the profile.

Bug #850 stays open and the pull request stays unmerged until the vetting agent has compared the figures with the raw files.

### Shared page notes

none
