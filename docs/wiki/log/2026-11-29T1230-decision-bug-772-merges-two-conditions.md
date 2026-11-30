## [2026-11-29] decision | Bug #772 (PR #778) merges as is; two conditions on the next deciding run

Vetted by Fable 5.2 under D13, on PR #778 at cc66bf17 (CI 71 of 71 green) and the guest run on fps-qa06.

- **Merge.** PR #778 merges as is.
  - The guest run shows 0 OOM lines, against 11 kills before.
  - Every level ends with exit code 0 or 1.
  - The guard names the cause of each of the 11 failed levels.
- **One-side budget.** Half of 3/4 less 256 MiB is accepted as the default.
  - The kills came at 6.2 to 6.4 GB resident, under the 6.55 GB that 7/8 gave, so the process brake needs the lower figure.
  - With it, the brake held at 209k to 223k live sides with 2.3 to 2.5 GiB left.
  - `--memory-limit` overrides it, and #766 replaces the judgment with a measured cost.
- **Session rate under rule C.** The budget does not move the compared level.
  - The kernel's passes ran at no more than 176k live sides.
  - A backlog deep enough to trip the brake already misses 90% of the offered load.
  - A refusal that follows such a backlog is an overload result.
- **Concurrency under rule C (condition 1).** The kernel ceiling falls from about 336k to about 285k sides per process.
  - That is below the 308,442 sessions the kernel arm held on 2026-11-29 with 4,169 MiB to spare, while AF_XDP keeps about 360k sessions.
  - The clause is not read against a kernel level that the kernel's own guard ceiling bounded. Either the deciding run adds a kernel concurrency ladder with `--memory-limit 6570MiB`, or AF_XDP must pass at least 277,598 (0.9 × 308,442) in every repeat.
  - Kernel cells at the default guard are published as memory bound. This is now an acceptance item of QA-06.
- **Starts held back by the open-loop cap (condition 2).** A deferred start is neither refused nor failed, and it still starts late.
  - The totals therefore do not show it, and a level can pass with up to 10% of its steady load held back.
  - Before the next deciding run, bug #780 counts these starts in the guard's end line as refused, so the level is not sustained.
  - This is not part of #778 and not a runner change.
- **Follow-ups, not blocking, folded into #780.**
  - The test `a_sixteen_gib_guest_carries_the_measured_levels` and the "349,000 sides" sentence of the Agent page still state the 7/8 ceiling.
  - A closed loop restarts refusals without a pause once 256 wait.
  - The open-loop cap of a both-sides process uses the whole ceiling.
