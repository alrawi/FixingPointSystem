## [2026-12-22] decision | TRN-46: the owner accepts the client p99 at 93,200 and 139,800 as measured; PR #848 may merge after the vetting has read the raw files

The owner was asked once, with the figures of both sessions (log 2026-12-22T0119): A, accept and merge; B, decline; C, run both heads side by side first. The question said that the client p99 of the revised head is 8% above main at 93,200 sessions a second (2.42 to 2.62 ms) and 18% above at 139,800 (2.87 to 3.39 ms) with the median 10 and 17% lower, that the first head cost 8 and 14%, that the revision did not fix it, and that 18% is past the 10% he accepted on 2026-12-16. His answer on 2026-12-22 at 02:20 UTC: "1, A".

- TRN-46 has an acceptance item with the accepted figures. It is for the head `2b411f30` and the session of 2026-12-21 only. The trade of 2026-12-16 and the bars of other packages do not change.
- PR #848 merges when the vetting agent has compared the figures with the raw files that the pull request carries, the branch has main, CI is green and the Jev gate passes. Bug #857 tracks the tail.
- The second question, whether the full raw archives may be published as a release, has no answer yet. Nothing is published. The archives stay on the guest and in one copy on the owner's laptop.
- Correction to log 2026-12-22T0119: the session of 2026-12-21 ended at 05:26 UTC and not at 06:00, which was the time it was read. Its first snapshot is of 03:32. The session of 2026-12-20 ended at 23:10 UTC. No figure changes.
- The Jev gate marked this change `test_weakened` at 0.5, its threshold. The vetting agent read it: a bar is waived for one head by the owner's own answer, and no test, check, other clause or other package changes, so it does not hold the merge.
